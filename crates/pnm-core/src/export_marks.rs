//! Angle arcs and measurements of an export scene, drawn the way the canvas draws them: the engine
//! decides where each arc, dimension line and number belongs, in every geometry.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::carry::{between, CARRIED};
use crate::export::{clip_parameters, pdf_writable, Scene, ScenePath, SceneText};
use crate::geometry::GeometryFamily;
use crate::marks::angle_mark;
use crate::measure::Quantity;
use crate::places::Drawn;
use crate::{Construction, ObjectId, ObjectKind, Style, Vec2};

/// The width of the SVG, whose pixels the sizes below are in.
pub(crate) const WIDTH_PX: f64 = 1200.0;
const ANGLE_RADIUS_PX: f64 = 34.0;
const ANGLE_LABEL_PX: f64 = 58.0;
/// How far from a corner what is said of it begins.
const CORNER_LABEL_PX: f64 = 14.0;
/// The least room between it and the creases beside it.
const CREASE_GAP_PX: f64 = 4.0;
pub(crate) const ARROW_PX: f64 = 10.0;
/// How far below a dimension line its number is centred.
const BELOW_PX: f64 = 15.0;
/// Height of one line of a text object, and its distance from the left of where it stands.
const TEXT_LINE_PX: f64 = 18.0;
const TEXT_INSET_PX: f64 = 6.0;
/// The size of a text, of the name of a curve, and about how wide a letter of that is.
const TEXT_PX: f64 = 15.0;
const NAME_PX: f64 = 16.0;
/// How thick the marks of a line are at most.
const MARK_PX: f64 = 1.8;
const LETTER_PX: f64 = 9.0;
/// The same in the PDF, whose letters are the largest beside its figure.
const PDF_LETTER_PX: f64 = 12.0;
/// Positions this far out are points at infinity of the projective chart: nothing is written there.
const FAR: f64 = 1.0e7;

/// The frame from `min` to `max`, widened to have the texts in it. How wide they are is estimated for the letters of the PDF,
/// the largest beside its figure; a very long text cannot be helped.
pub(crate) fn with_texts(
    construction: &Construction,
    mut min: Vec2,
    mut max: Vec2,
) -> (Vec2, Vec2) {
    let live = construction.live_texts();
    let texts: Vec<(Vec2, f64, f64)> = construction
        .text_positions()
        .into_iter()
        .filter_map(|(id, at)| {
            let object = construction.get(id).filter(|o| !o.hidden)?;
            let ObjectKind::Text { content, math, .. } = &object.kind else {
                return None;
            };
            let content = live.get(&id).map_or(content, |text| &text.shown);
            let plain = if *math {
                crate::tex::plain_text(content)
            } else {
                content.clone()
            };
            let wide = plain.lines().map(|l| l.chars().count()).max()?;
            let (w, h) = (
                2.0 * TEXT_INSET_PX + PDF_LETTER_PX * wide as f64,
                TEXT_LINE_PX * (plain.lines().count() + 1) as f64,
            );
            Some((at, (w / WIDTH_PX).min(0.5), (h / WIDTH_PX).min(0.5)))
        })
        .collect();
    for (at, ..) in &texts {
        min = Vec2::new(min.x.min(at.x), min.y.min(at.y));
    }
    // A wider picture is drawn smaller, and its texts take more of it.
    for (at, w, _) in &texts {
        max.x = max.x.max((at.x - min.x * w) / (1.0 - w));
    }
    for (at, _, h) in &texts {
        max.y = max.y.max(at.y + h * (max.x - min.x));
    }
    (min, max)
}

/// A value as the canvas writes it: four significant digits at most and no trailing zeros.
pub(crate) fn number(value: f64) -> String {
    if value == f64::INFINITY {
        return "∞".into();
    }
    if !value.is_finite() {
        return "undefined".into();
    }
    let size = value.abs();
    let text = if value == 0.0 {
        "0".into()
    } else if !(1e-3..1e5).contains(&size) {
        let text = format!("{value:.3e}");
        match text.split_once('e') {
            Some((digits, power)) if !power.starts_with('-') => format!("{digits}e+{power}"),
            _ => text,
        }
    } else {
        let exponent = size.log10().floor() as i32;
        let text = if exponent > 3 {
            let step = 10f64.powi(exponent - 3);
            format!("{:.0}", (value / step).round() * step)
        } else {
            format!("{value:.*}", (3 - exponent).max(0) as usize)
        };
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            text
        }
    };
    text.replace('-', "−")
}

fn thin(style: &Option<Style>, opacity: f64) -> Style {
    let style = style.clone().unwrap_or_default();
    Style {
        width: Some(1.2),
        opacity: Some(style.opacity.unwrap_or(1.0) * opacity),
        ..style
    }
}

/// The zero vector: a small ring where it stands.
pub(crate) fn zero_ring(at: Vec2, size: f64, style: Style) -> ScenePath {
    let steps = 32;
    ScenePath {
        runs: vec![(0..=steps)
            .map(|i| {
                let angle = TAU * f64::from(i) / f64::from(steps);
                at + Vec2::new(angle.cos(), angle.sin()) * size
            })
            .collect()],
        filled: false,
        style,
    }
}

/// The outline of an arrowhead at `tip`, pointing away from `from`: the tip first and last.
pub(crate) fn head_of(tip: Vec2, from: Vec2, size: f64) -> Option<[Vec2; 4]> {
    let along = tip - from;
    let length = along.length();
    let back = along * (-size / length);
    let side = Vec2::new(-back.y, back.x) * 0.31;
    (length > 0.0).then(|| [tip, tip + back + side, tip + back - side, tip])
}

/// A filled arrowhead at `tip`, pointing away from `from`.
fn arrowhead(tip: Vec2, from: Vec2, size: f64, style: Style) -> Option<ScenePath> {
    Some(ScenePath {
        runs: vec![head_of(tip, from, size)?.to_vec()],
        filled: true,
        style,
    })
}

/// The colours neighbouring regions take in turn.
const REGION_TONES: [&str; 6] = [
    "#4fa3bd", "#2fb88a", "#f2c35e", "#e0603f", "#c48ac4", "#a9a3e0",
];

/// The part of a region that a picture with these corners shows.
fn region_within(ring: &[Vec2], min: Vec2, max: Vec2) -> Vec<Vec2> {
    let sides: [fn(Vec2, Vec2, Vec2) -> f64; 4] = [
        |p, min, _| p.x - min.x,
        |p, _, max| max.x - p.x,
        |p, min, _| p.y - min.y,
        |p, _, max| max.y - p.y,
    ];
    let mut out = ring.to_vec();
    for inside in sides {
        let n = out.len();
        out = (0..n)
            .flat_map(|k| {
                let (a, b) = (out[k], out[(k + 1) % n]);
                let (da, db) = (inside(a, min, max), inside(b, min, max));
                let own = (da >= 0.0).then_some(a);
                let cut = ((da >= 0.0) != (db >= 0.0)).then(|| a + (b - a) * (da / (da - db)));
                own.into_iter().chain(cut)
            })
            .collect();
    }
    out
}

/// The parts of a line of a diagram that a picture with these corners shows.
fn line_within(run: &[Vec2], min: Vec2, max: Vec2) -> Vec<Vec<Vec2>> {
    let mut out: Vec<Vec<Vec2>> = Vec::new();
    for w in run.windows(2) {
        let way = w[1] - w[0];
        let Some((s, t)) = clip_parameters(w[0], way, 0.0, 1.0, min, max) else {
            continue;
        };
        let (from, to) = (w[0] + way * s, w[0] + way * t);
        match out.last_mut().filter(|last| last.last() == Some(&from)) {
            Some(last) => last.push(to),
            None => out.push(vec![from, to]),
        }
    }
    out
}

/// The regions of places nearest to some points, each in a colour, and the lines between them or between neighbours.
fn nearest(construction: &Construction, scene: &Scene) -> Vec<ScenePath> {
    let mut out = Vec::new();
    for (id, regions) in construction.nearest_regions(construction.view_map()) {
        let Some(object) = construction.get(id).filter(|o| !o.hidden) else {
            continue;
        };
        let style = object.style.clone().unwrap_or_default();
        for (k, (.., ring)) in regions.cells.iter().enumerate() {
            out.push(ScenePath {
                runs: vec![region_within(ring, scene.min, scene.max)],
                filled: true,
                style: Style {
                    color: Some(REGION_TONES[k % REGION_TONES.len()].into()),
                    opacity: Some(style.opacity.unwrap_or(1.0) * 0.24),
                    ..Style::default()
                },
            });
        }
        let lines = regions.runs.iter();
        out.push(ScenePath {
            runs: lines
                .flat_map(|run| line_within(run, scene.min, scene.max))
                .collect(),
            filled: false,
            style,
        });
    }
    out.retain(|path| path.runs.iter().any(|run| run.len() > 1));
    out
}

/// The most room an arrow on its way round a polygon takes, as on the canvas.
const CARRIED_PX: f64 = 30.0;

/// An arrow carried round a polygon: where it was on its way, faintly, and how it left and came back.
fn carried(arrows: &[f64], style: &Option<Style>, unit: f64) -> Vec<ScenePath> {
    let places: Vec<(Vec2, Vec2)> = arrows
        .chunks(4)
        .map(|a| (Vec2::new(a[0], a[1]), Vec2::new(a[2], a[3])))
        .collect();
    let Some(last) = places.len().checked_sub(1).filter(|last| *last > 0) else {
        return Vec::new();
    };
    let length: f64 = places.windows(2).map(|w| w[0].0.distance(w[1].0)).sum();
    let most = CARRIED_PX * unit;
    let size = most.min(length / CARRIED as f64 * 1.1);
    let draw = |which: &[usize], size: f64, style: Style| {
        let (mut shafts, mut heads) = (Vec::new(), Vec::new());
        for k in which {
            let (at, way) = places[*k];
            let (tip, head) = (at + way * size, (size * 0.42).min(ARROW_PX * 0.7 * unit));
            shafts.push(vec![at, tip - way * (head * 0.8)]);
            heads.extend(head_of(tip, at, head).map(|h| h.to_vec()));
        }
        [(shafts, false), (heads, true)].map(|(runs, filled)| ScenePath {
            runs,
            filled,
            style: style.clone(),
        })
    };
    let ends = Style {
        width: Some(2.0),
        ..thin(style, 1.0)
    };
    draw(&between(last), size, thin(style, 0.42))
        .into_iter()
        .chain(draw(&[0, last], most.min(size * 1.5), ends))
        .collect()
}

/// Texts, line by line, standing above and to the right of where they are.
pub(crate) fn add_texts(construction: &Construction, scene: &mut Scene) {
    let unit = scene.width() / WIDTH_PX;
    let shown = |id: ObjectId| construction.get(id).filter(|o| !o.hidden);
    let live = construction.live_texts();
    for (id, corner) in construction.text_positions() {
        let Some(object) = shown(id) else { continue };
        let corner = construction.view_map().text_place(corner);
        let ObjectKind::Text { content, math, .. } = &object.kind else {
            continue;
        };
        let content = live.get(&id).map_or(content, |text| &text.shown);
        let lines: Vec<&str> = content.lines().collect();
        for (row, line) in lines.iter().enumerate() {
            let up = (lines.len() - row) as f64 - 0.5;
            scene.texts.push(SceneText {
                of: Some((id, corner)),
                tex: math.then(|| (*line).into()),
                name: false,
                position: corner + Vec2::new(TEXT_INSET_PX, up * TEXT_LINE_PX) * unit,
                rotation: 0.0,
                text: if *math {
                    crate::tex::plain_text(line)
                } else {
                    (*line).into()
                },
                from_left: true,
                serif: false,
                scale: 1.0,
            });
        }
    }
}

pub(crate) fn add_marks(construction: &Construction, scene: &mut Scene) {
    let pixels_per_unit = WIDTH_PX / scene.width();
    let unit = 1.0 / pixels_per_unit;
    let shown = |id: ObjectId| construction.get(id).filter(|o| !o.hidden);

    for (id, vertex, first, sweep, size) in construction.view_angles(construction.view_map()) {
        let Some(object) = shown(id) else { continue };
        let at = |angle: f64, radius: f64| vertex + Vec2::new(angle.cos(), angle.sin()) * radius;
        let spacetime = construction.geometry.family == GeometryFamily::Minkowski
            || construction.ck_spacetime();
        let mark = angle_mark(
            object.style.as_ref(),
            sweep,
            construction.is_right_angle(size),
        );
        let place = |(part, distance): &(f64, f64)| {
            at(first + sweep * part, ANGLE_RADIUS_PX * distance * unit)
        };
        scene.paths.push(ScenePath {
            runs: mark
                .runs
                .iter()
                .map(|run| run.iter().map(place).collect())
                .collect(),
            filled: false,
            style: thin(&object.style, 0.85),
        });
        // The angle of parallelism is a measurement and writes its own number below.
        if matches!(object.kind, ObjectKind::Measure { .. })
            || object.style.as_ref().is_some_and(|s| s.size_hidden)
        {
            continue;
        }
        scene.texts.push(SceneText {
            of: None,
            tex: None,
            name: false,
            from_left: false,
            serif: false,
            position: at(
                first + sweep / 2.0,
                (ANGLE_LABEL_PX + ANGLE_RADIUS_PX * mark.outward) * unit,
            ),
            rotation: 0.0,
            // Spacetime measures an angle as a rapidity, which is not an angle of the paper.
            text: if spacetime {
                format!("φ = {}", number(size))
            } else {
                format!("{:.1}°", size.to_degrees())
            },
            scale: 1.0,
        });
    }

    add_texts(construction, scene);

    // The marks of lines, and the names of curves in the size of the names of points and centred.
    let named = |o: &crate::GeometryObject| {
        o.kind.is_named_curve() && o.style.as_ref().is_some_and(|s| s.name_shown)
    };
    let mut beside = (construction.objects.iter())
        .filter(|o| !o.hidden && (named(o) || o.is_marked()))
        .peekable();
    if beside.peek().is_some() {
        let map = construction.view_map();
        let curves = construction.view_curves(map, pixels_per_unit, 0.25);
        let frame = (scene.min, scene.max);
        let drawn = Drawn::new(construction, map, frame, pixels_per_unit, &curves);
        for object in beside {
            if object.is_marked() {
                let style = object.style.clone().unwrap_or_default();
                let (ticks, arrows) = (style.ticks.into(), style.parallel.into());
                let strokes = drawn.marks(object.id, ticks, arrows, None);
                scene.paths.push(ScenePath {
                    runs: strokes.map_or_else(Vec::new, |(_, runs)| runs),
                    filled: false,
                    style: Style {
                        dash: crate::Dash::Solid,
                        width: Some(style.width.unwrap_or(MARK_PX).min(MARK_PX)),
                        ..style
                    },
                });
            }
            let Some(name) = object.label.as_ref().filter(|_| named(object)) else {
                continue;
            };
            let half = Vec2::new(0.5 * LETTER_PX * name.chars().count() as f64, 0.5 * NAME_PX);
            let moved = object.style.as_ref().and_then(|s| s.name_offset);
            if let Some(place) = drawn.name(object.id, half, moved.unwrap_or_default()) {
                scene.texts.push(SceneText {
                    of: None,
                    tex: None,
                    name: true,
                    position: place.at,
                    rotation: 0.0,
                    text: name.clone(),
                    from_left: false,
                    serif: false,
                    scale: NAME_PX / TEXT_PX,
                });
            }
        }
    }

    let regions = nearest(construction, scene);
    scene.paths.splice(0..0, regions);

    for (id, arrows) in construction.carried_arrows(construction.view_map()) {
        if let Some(object) = shown(id) {
            scene.paths.extend(carried(&arrows, &object.style, unit));
        }
    }

    for measured in construction.view_measurements(construction.view_map(), pixels_per_unit) {
        let Some(object) = shown(measured.id) else {
            continue;
        };
        let quantity = match object.kind {
            ObjectKind::Measure { quantity, .. } => Some(quantity),
            ObjectKind::GraphArea(_) => None,
            _ => continue,
        };
        if quantity.is_none() && object.style.as_ref().is_some_and(|s| s.size_hidden) {
            continue;
        }
        let value = measured.value.unwrap_or(f64::NAN);
        // In spacetime a length is written by its kind: a proper distance, a proper time, or none.
        let spacetime = (construction.geometry.family == GeometryFamily::Minkowski
            || construction.ck_spacetime()
            || construction
                .plane_rules()
                .is_some_and(|plane| plane.is_spacetime()))
            && !matches!(quantity, Some(Quantity::Area | Quantity::Redshift));
        // A number at infinity, or where the model shows nothing (NaN), is not written.
        if !measured.anchor.x.is_finite()
            || measured.anchor.x.abs().max(measured.anchor.y.abs()) > FAR
        {
            continue;
        }
        let Some(dimension) = measured.dimension else {
            let text_scale = object.style.as_ref().map_or(1.0, Style::text_scale);
            let mut text = SceneText {
                of: None,
                tex: None,
                name: false,
                from_left: false,
                serif: false,
                position: measured.anchor,
                rotation: 0.0,
                text: if spacetime {
                    interval_text(value)
                } else if let Some(ratio) = construction.cross_ratio(measured.id) {
                    format!("{} = {}", Quantity::CrossRatio.symbol(), complex(ratio))
                } else {
                    format!(
                        "{} = {}{}",
                        construction.measure_name(measured.id),
                        number(value),
                        if matches!(
                            quantity,
                            Some(Quantity::ParallelAngle | Quantity::Corner | Quantity::Turn)
                        ) {
                            "°"
                        } else {
                            ""
                        }
                    )
                },
                scale: text_scale,
            };
            // What is said of a corner stands beside it, in its widest angle.
            if let ObjectKind::Measure {
                quantity: Quantity::Corner,
                targets,
            } = &object.kind
            {
                let fan = targets.first().and_then(|id| construction.fan_at(*id));
                let (half, middle) =
                    (fan.and_then(|fan| fan.roomiest())).unwrap_or((PI, -FRAC_PI_2));
                // As large as it is in the PDF, where the Greek letters are spelt out.
                let letters = pdf_writable(&text.text, None).chars().count() as f64;
                let wide = 0.5 * text_scale * PDF_LETTER_PX * letters;
                let tall = 0.5 * text_scale * PDF_LETTER_PX / LETTER_PX * TEXT_LINE_PX;
                // How far the box of the words goes from its middle towards a direction.
                let towards = |angle: f64| angle.cos().abs() * wide + angle.sin().abs() * tall;
                let mut reach = CORNER_LABEL_PX + towards(middle);
                if half < FRAC_PI_2 {
                    // Clear of the creases on both sides.
                    for side in [middle - half - FRAC_PI_2, middle + half + FRAC_PI_2] {
                        reach = reach.max((CREASE_GAP_PX + towards(side)) / half.sin());
                    }
                }
                text.position = measured.anchor
                    + Vec2::new(middle.cos(), middle.sin()) * (reach / pixels_per_unit);
            }
            scene.texts.push(text);
            continue;
        };
        let style = thin(&object.style, 0.6);
        // A line that goes over the rim of the elliptic disk has a NaN point where it does.
        let runs = std::iter::once(&dimension.line)
            .chain(dimension.feet.iter())
            .flat_map(|path| path.split(|p| !p.x.is_finite()))
            .filter(|run| run.len() > 1)
            .map(<[Vec2]>::to_vec)
            .collect();
        scene.paths.push(ScenePath {
            runs,
            filled: false,
            style: style.clone(),
        });
        let line = &dimension.line;
        if line.len() < 2 {
            continue;
        }
        let last = line.len() - 1;
        // An end with no gauge line is open: the segment goes on to infinity there. Where the way back is another the arrow
        // points one way only.
        for (end, tip, from) in [(0, 0, 2.min(last)), (1, last, last.saturating_sub(2))] {
            if !dimension.feet[end].is_empty() && !(end == 0 && construction.geometry.one_way()) {
                scene.paths.extend(arrowhead(
                    line[tip],
                    line[from],
                    ARROW_PX * unit,
                    style.clone(),
                ));
            }
        }
        // The number stands just below the line, turned to run along it, the right way up.
        let middle = dimension.middle;
        let nearest = (0..=last)
            .min_by(|&a, &b| {
                line[a]
                    .distance(middle)
                    .total_cmp(&line[b].distance(middle))
            })
            .unwrap_or(0);
        let beside = |i: usize| {
            if line[i].x.is_finite() {
                line[i]
            } else {
                line[nearest]
            }
        };
        let (before, after) = (
            beside(nearest.saturating_sub(1)),
            beside((nearest + 1).min(last)),
        );
        let mut rotation = (after.y - before.y).atan2(after.x - before.x);
        if rotation > FRAC_PI_2 + 1e-9 {
            rotation -= PI;
        } else if rotation < -FRAC_PI_2 + 1e-9 {
            rotation += PI;
        }
        let below = Vec2::new(rotation.sin(), -rotation.cos());
        scene.texts.push(SceneText {
            of: None,
            tex: None,
            name: false,
            from_left: false,
            serif: false,
            position: middle + below * (BELOW_PX * unit),
            rotation,
            text: if spacetime {
                interval_text(value)
            } else {
                number(value)
            },
            scale: object.style.as_ref().map_or(1.0, Style::text_scale),
        });
    }
}

/// `σ` for a proper distance, `τ` for a proper time, `s = 0` along light.
pub(crate) fn interval_text(value: f64) -> String {
    if value > 0.0 {
        format!("σ = {}", number(value))
    } else if value < 0.0 {
        format!("τ = {}", number(-value))
    } else if value == 0.0 {
        "s = 0".into()
    } else {
        "undefined".into()
    }
}

/// A complex number, and a real one as such.
fn complex(value: Vec2) -> String {
    if value.y == 0.0 {
        return number(value.x);
    }
    let sign = if value.y < 0.0 { "−" } else { "+" };
    format!("{} {sign} {}i", number(value.x), number(value.y.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_a_corner_stands_beside_it_and_can_be_written() {
        let mut c = Construction::new_origami();
        let middle = c.add_point(Vec2::ZERO).unwrap();
        for end in [
            Vec2::new(2.0, 0.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(-2.0, 0.0),
        ] {
            let end = c.add_point(end).unwrap();
            c.add_segment(middle, end).unwrap();
        }
        c.add_measure(Quantity::Corner, vec![middle]).unwrap();
        let scene = build_scene(&c).unwrap();
        let said = scene
            .texts
            .iter()
            .find(|t| t.text.starts_with('α'))
            .unwrap();
        // The widest angle is the lower half.
        assert!(said.position.x.abs() < 1e-9 && said.position.y < 0.0);
        // In a narrower one it stands farther out, clear of the creases.
        let near = said.position.length();
        for end in [Vec2::new(1.5, -2.0), Vec2::new(-1.5, -2.0)] {
            let end = c.add_point(end).unwrap();
            c.add_segment(middle, end).unwrap();
        }
        let scene = build_scene(&c).unwrap();
        let said = scene
            .texts
            .iter()
            .find(|t| t.text.starts_with('α'))
            .unwrap();
        assert!(said.position.length() > 1.2 * near, "{:?}", said.position);
        let options = crate::export::ExportOptions::default();
        let tikz = crate::export::to_tikz(&c, &options).unwrap();
        assert!(tikz.contains("$\\alpha$$_1$+$\\alpha$$_3$"), "{tikz}");
        let pdf = crate::export::to_pdf(&c, &options).unwrap();
        assert!(String::from_utf8_lossy(&pdf).contains("alpha1+alpha3"));
    }

    #[test]
    fn a_picture_has_room_for_its_texts() {
        let mut c = Construction::new();
        c.add_point(Vec2::ZERO).unwrap();
        c.add_point(Vec2::new(4.0, 2.0)).unwrap();
        let plain = build_scene(&c).unwrap();
        c.add_text("in it", Vec2::new(1.0, 1.0), None).unwrap();
        let within = build_scene(&c).unwrap();
        assert_eq!((within.min, within.max), (plain.min, plain.max));
        c.add_text("beside all of it", Vec2::new(4.5, -3.0), None)
            .unwrap();
        let wide = build_scene(&c).unwrap();
        let unit = (wide.max.x - wide.min.x) / WIDTH_PX;
        assert!(wide.min.y <= -3.0 && wide.max.x >= 4.5 + 16.0 * 12.0 * unit);
        assert_eq!(wide.max.y, plain.max.y);
    }
    use crate::export::{build_scene, to_pdf, to_svg, to_tikz, ExportOptions};

    #[test]
    fn numbers_read_as_on_screen() {
        assert_eq!(number(5.0), "5");
        assert_eq!(number(12.566_370), "12.57");
        assert_eq!(number(-0.5), "−0.5");
        assert_eq!(number(12_345.6), "12350");
        assert_eq!(number(123_456.0), "1.235e+5");
        assert_eq!(number(f64::INFINITY), "∞");
        assert_eq!(number(f64::NAN), "undefined");
    }

    #[test]
    fn angles_and_measurements_reach_every_format() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(3.0, 0.0)).unwrap();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.0, 4.0)).unwrap();
        c.add_angle(a, o, b).unwrap();
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        let triangle = c.add_polygon(&[a, o, b]).unwrap();
        c.add_measure(Quantity::Area, vec![triangle]).unwrap();
        let scene = build_scene(&c).unwrap();
        let texts: Vec<&str> = scene.texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, ["90.0°", "5", "A = 6"]);
        let options = ExportOptions::default();
        let svg = to_svg(&c, &options).unwrap();
        assert!(svg.contains(">90.0°</text>") && svg.contains(">A = 6</text>"));
        assert!(svg.contains("rotate("), "the number runs along its line");
        let tikz = to_tikz(&c, &options).unwrap();
        assert!(tikz.contains("$^\\circ$") && tikz.contains("A = 6"));
        let pdf = String::from_utf8(to_pdf(&c, &options).unwrap()).unwrap();
        assert!(pdf.contains("(A = 6) Tj") && pdf.contains(" Tm "));
    }

    #[test]
    fn an_arrow_carried_round_reaches_every_format() {
        let mut c = Construction::new_spherical();
        let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0)]
            .map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        let octant = c.add_polygon(&corners).unwrap();
        let without = build_scene(&c).unwrap().paths.len();
        let turn = c.add_measure(Quantity::Turn, vec![octant]).unwrap();
        let scene = build_scene(&c).unwrap();
        // The arrows on the way and the two at the corner, each as shafts and heads.
        let arrows = &scene.paths[scene.paths.len() - 4..];
        assert_eq!(scene.paths.len(), without + 4);
        assert_eq!(arrows[0].runs.len(), CARRIED - 1);
        assert_eq!((arrows[2].runs.len(), arrows[3].runs.len()), (2, 2));
        assert_eq!(scene.texts[0].text, "turn = 90°");
        let options = ExportOptions::default();
        assert!(to_svg(&c, &options).unwrap().contains(">turn = 90°</text>"));
        assert!(to_tikz(&c, &options).unwrap().contains("turn = 90"));
        assert!(to_pdf(&c, &options).is_ok());
        c.set_hidden(turn, true).unwrap();
        assert_eq!(build_scene(&c).unwrap().paths.len(), without);
    }

    #[test]
    fn marks_reach_every_format_in_one_size() {
        for scale in [1.0, 100.0] {
            let mut c = Construction::new();
            let a = c.add_point(Vec2::new(3.0, 0.0) * scale).unwrap();
            let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
            let b = c.add_point(Vec2::new(0.0, 4.0) * scale).unwrap();
            let side = c.add_segment(o, a).unwrap();
            let angle = c.add_angle(a, o, b).unwrap();
            let marked = |ticks, parallel, square, size_hidden| Style {
                ticks,
                parallel,
                square,
                size_hidden,
                ..Style::default()
            };
            let plain = build_scene(&c).unwrap();
            assert_eq!((plain.paths.len(), plain.texts.len()), (1, 1));
            c.set_style(side, Some(marked(2, 1, false, false))).unwrap();
            c.set_style(angle, Some(marked(0, 0, true, true))).unwrap();
            let scene = build_scene(&c).unwrap();
            let [square, marks] = &scene.paths[..] else {
                panic!("the square and the marks");
            };
            assert!(scene.texts.is_empty(), "the size is hidden");
            let pixels = WIDTH_PX / scene.width();
            let corner = square.runs[0][square.runs[0].len() / 2];
            assert!((corner.x - corner.y).abs() * pixels < 1e-6);
            assert!((corner.x * pixels - 0.7 * ANGLE_RADIUS_PX).abs() < 1e-6);
            assert_eq!(marks.runs.len(), 3);
            assert!((marks.runs[0][0].distance(marks.runs[0][1]) * pixels - 12.0).abs() < 1e-6);
            let options = ExportOptions::default();
            let more = |text: &str, sign: &str| text.matches(sign).count();
            let svg = to_svg(&c, &options).unwrap();
            assert_eq!(more(&svg, "<polyline"), 4, "{svg}");
            assert!(more(&to_tikz(&c, &options).unwrap(), "\\draw") >= 4);
            assert!(!to_pdf(&c, &options).unwrap().is_empty());
        }
    }

    #[test]
    fn a_measurement_is_written_at_its_text_size() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.0, 4.0)).unwrap();
        let d = c.add_point(Vec2::new(3.0, 0.0)).unwrap();
        let triangle = c.add_polygon(&[a, b, d]).unwrap();
        let area = c.add_measure(Quantity::Area, vec![triangle]).unwrap();
        let big = |size| Style {
            text_size: Some(size),
            ..Style::default()
        };
        // Out of range is refused and changes nothing.
        assert!(c.set_style(area, Some(big(200.0))).is_err());
        assert!(c.set_style(area, Some(big(f64::NAN))).is_err());
        c.set_style(area, Some(big(24.0))).unwrap();
        let scene = build_scene(&c).unwrap();
        assert_eq!(scene.texts[0].scale, 2.0);
        let options = ExportOptions::default();
        assert!(to_svg(&c, &options).unwrap().contains("font-size=\"30\""));
        assert!(to_tikz(&c, &options).unwrap().contains("scale=2, "));
        let pdf = String::from_utf8(to_pdf(&c, &options).unwrap()).unwrap();
        assert!(pdf.contains("BT /F1 19 Tf"));
        // It is saved with the document.
        let json = c.to_json().unwrap();
        assert!(json.contains("text_size"));
        assert_eq!(
            Construction::from_json(&json)
                .unwrap()
                .get(area)
                .unwrap()
                .style,
            Some(big(24.0))
        );
    }

    #[test]
    fn a_hyperbolic_angle_is_drawn_and_hidden_marks_are_not() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.4, 0.0)).unwrap();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.0, 0.4)).unwrap();
        let angle = c.add_angle(a, o, b).unwrap();
        let length = c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        assert_eq!(build_scene(&c).unwrap().texts.len(), 2);
        c.set_hidden(angle, true).unwrap();
        c.set_hidden(length, true).unwrap();
        let scene = build_scene(&c).unwrap();
        assert!(scene.texts.is_empty() && scene.paths.is_empty());
    }
}

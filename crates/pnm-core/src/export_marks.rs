//! Angle arcs and measurements of an export scene, drawn the way the canvas draws them: the engine
//! decides where each arc, dimension line and number belongs, in every geometry.

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::export::{Scene, ScenePath, SceneText};
use crate::geometry::GeometryFamily;
use crate::measure::Quantity;
use crate::{Construction, ObjectId, ObjectKind, Style, Vec2};

/// The width of the SVG, whose pixels the sizes below are in.
const WIDTH_PX: f64 = 1200.0;
const ANGLE_RADIUS_PX: f64 = 34.0;
const ANGLE_LABEL_PX: f64 = 58.0;
const ARROW_PX: f64 = 10.0;
/// How far below a dimension line its number is centred.
const BELOW_PX: f64 = 15.0;
/// Height of one line of a text object, and its distance from the left of where it stands.
const TEXT_LINE_PX: f64 = 18.0;
const TEXT_INSET_PX: f64 = 6.0;
/// Positions this far out are points at infinity of the projective chart: nothing is written there.
const FAR: f64 = 1.0e7;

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

/// Every angle of the document as `(id, vertex, first arm in radians, anticlockwise sweep, size)`: the last
/// is what the angle measures, which a model that bends angles does not draw.
pub(crate) fn angles(construction: &Construction) -> Vec<(ObjectId, Vec2, f64, f64, f64)> {
    match construction.geometry.family {
        GeometryFamily::Hyperbolic
        | GeometryFamily::Spherical
        | GeometryFamily::Elliptic
        | GeometryFamily::Curvature
        | GeometryFamily::Torus
        | GeometryFamily::Mobius
        | GeometryFamily::KleinBottle
        | GeometryFamily::Riemannian
        | GeometryFamily::Inversive => construction.view_angles(construction.view_map()),
        GeometryFamily::Projective | GeometryFamily::Normed | GeometryFamily::Hilbert => Vec::new(),
        GeometryFamily::Minkowski => construction.minkowski_angles(),
        GeometryFamily::CayleyKlein => construction.ck_angles(),
        GeometryFamily::Euclidean => {
            let positions = construction.positions();
            let straights = construction.straight_geometries();
            let heading = |d: Vec2| d.y.atan2(d.x);
            construction
                .objects
                .iter()
                .filter_map(|object| {
                    let (vertex, from, to) = match &object.kind {
                        ObjectKind::Angle { a, vertex, b } => {
                            let v = *positions.get(vertex)?;
                            (v, *positions.get(a)? - v, *positions.get(b)? - v)
                        }
                        ObjectKind::LineAngle { first, second } => {
                            let (f, g) = (straights.get(first)?, straights.get(second)?);
                            let det = f.direction.x * g.direction.y - f.direction.y * g.direction.x;
                            // Parallel lines have no vertex to draw at.
                            let t = ((g.origin.x - f.origin.x) * g.direction.y
                                - (g.origin.y - f.origin.y) * g.direction.x)
                                / det;
                            if !t.is_finite() {
                                return None;
                            }
                            (f.origin + f.direction * t, f.direction, g.direction)
                        }
                        _ => return None,
                    };
                    let first = heading(from);
                    let sweep = (heading(to) - first).rem_euclid(TAU);
                    Some((object.id, vertex, first, sweep, sweep))
                })
                .collect()
        }
    }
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

/// A filled arrowhead at `tip`, pointing away from `from`.
fn arrowhead(tip: Vec2, from: Vec2, size: f64, style: Style) -> Option<ScenePath> {
    let along = tip - from;
    let length = along.length();
    if length <= 0.0 {
        return None;
    }
    let back = along * (-size / length);
    let side = Vec2::new(-back.y, back.x) * 0.31;
    Some(ScenePath {
        runs: vec![vec![tip, tip + back + side, tip + back - side, tip]],
        filled: true,
        style,
    })
}

pub(crate) fn add_marks(construction: &Construction, scene: &mut Scene) {
    let pixels_per_unit = WIDTH_PX / scene.width();
    let unit = 1.0 / pixels_per_unit;
    let shown = |id: ObjectId| construction.get(id).filter(|o| !o.hidden);

    for (id, vertex, first, sweep, size) in angles(construction) {
        let Some(object) = shown(id) else { continue };
        let at = |angle: f64, radius: f64| vertex + Vec2::new(angle.cos(), angle.sin()) * radius;
        let steps = 2 + (sweep / TAU * 72.0).ceil() as u32;
        scene.paths.push(ScenePath {
            runs: vec![(0..=steps)
                .map(|i| {
                    let angle = first + sweep * f64::from(i) / f64::from(steps);
                    at(angle, ANGLE_RADIUS_PX * unit)
                })
                .collect()],
            filled: false,
            style: thin(&object.style, 0.85),
        });
        // The angle of parallelism is a measurement and writes its own number below.
        if matches!(object.kind, ObjectKind::Measure { .. }) {
            continue;
        }
        scene.texts.push(SceneText {
            from_left: false,
            position: at(first + sweep / 2.0, ANGLE_LABEL_PX * unit),
            rotation: 0.0,
            // Spacetime measures an angle as a rapidity, which is not an angle of the paper.
            text: if construction.geometry.family == GeometryFamily::Minkowski
                || construction.ck_spacetime()
            {
                format!("φ = {}", number(size))
            } else {
                format!("{:.1}°", size.to_degrees())
            },
            scale: 1.0,
        });
    }

    // Texts, line by line, standing above and to the right of where they are.
    let live = construction.live_texts();
    for (id, corner) in construction.text_positions() {
        let Some(object) = shown(id) else { continue };
        let corner = construction.view_map().text_place(corner);
        let ObjectKind::Text { content, .. } = &object.kind else {
            continue;
        };
        let content = live.get(&id).map_or(content, |text| &text.shown);
        let lines: Vec<&str> = content.lines().collect();
        for (row, line) in lines.iter().enumerate() {
            let up = (lines.len() - row) as f64 - 0.5;
            scene.texts.push(SceneText {
                position: corner + Vec2::new(TEXT_INSET_PX, up * TEXT_LINE_PX) * unit,
                rotation: 0.0,
                text: (*line).into(),
                from_left: true,
                scale: 1.0,
            });
        }
    }

    for measured in construction.view_measurements(construction.view_map(), pixels_per_unit) {
        let Some(object) = shown(measured.id) else {
            continue;
        };
        let ObjectKind::Measure { quantity, .. } = object.kind else {
            continue;
        };
        let value = measured.value.unwrap_or(f64::NAN);
        // In spacetime a length is written by its kind: a proper distance, a proper time, or none.
        let spacetime = (construction.geometry.family == GeometryFamily::Minkowski
            || construction.ck_spacetime())
            && quantity != Quantity::Area;
        // A number at infinity, or where the model shows nothing (NaN), is not written.
        if !measured.anchor.x.is_finite()
            || measured.anchor.x.abs().max(measured.anchor.y.abs()) > FAR
        {
            continue;
        }
        let Some(dimension) = measured.dimension else {
            scene.texts.push(SceneText {
                from_left: false,
                position: measured.anchor,
                rotation: 0.0,
                text: if spacetime {
                    interval_text(value)
                } else if let Some(ratio) = construction.cross_ratio(measured.id) {
                    format!("{} = {}", quantity.symbol(), complex(ratio))
                } else {
                    format!(
                        "{} = {}{}",
                        construction.measure_name(measured.id),
                        number(value),
                        if quantity == Quantity::ParallelAngle {
                            "°"
                        } else {
                            ""
                        }
                    )
                },
                scale: object.style.as_ref().map_or(1.0, Style::text_scale),
            });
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
        // An end with no gauge line is open: the segment goes on to infinity there.
        for (end, tip, from) in [(0, 0, 2.min(last)), (1, last, last.saturating_sub(2))] {
            if !dimension.feet[end].is_empty() {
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
            from_left: false,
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

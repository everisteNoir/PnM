//! Publication exports: SVG, TikZ and PDF, all produced from one shared [`Scene`].
//!
//! The scene is computed once in world coordinates (lines already clipped to the view, labels resolved),
//! so every format shows the same drawing. Output is built only from numbers and escaped text; no
//! user-provided markup is ever embedded verbatim.

use crate::export_folded::FoldedPaper;
use crate::fold_arrows::FoldArrows;
use crate::geometry::GeometryFamily;
use crate::planes::PlaneConfig;
use crate::tex::latex_line;
use crate::typeset::{SceneShape, Stroke, Typeset};
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Style, Vec2};

/// Look of an export. `Print` is dark ink on white; `Universe` mirrors the on-screen black theme; `Manim` is white
/// paper like `Print`, with each kind of object in darker shades of the Manim theme's colours, which read on white.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    #[default]
    Print,
    Universe,
    Manim,
}

/// Points of a PDF or TikZ drawing for a pixel of the screen, for what has a size of its own.
const PDF_SCALE: f64 = 0.6;

/// The built-in PDF font used for labels when no font file is embedded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PdfFace {
    #[default]
    Helvetica,
    Times,
    Courier,
}

impl PdfFace {
    fn base_font(self) -> &'static str {
        match self {
            Self::Helvetica => "Helvetica",
            Self::Times => "Times-Roman",
            Self::Courier => "Courier",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportOptions {
    pub theme: Theme,
    pub face: PdfFace,
    pub grid: bool,
    pub axes: bool,
    pub labels: bool,
    /// The texts with formulas as the page has typeset them; without that they are written as plain words.
    pub typeset: Vec<Typeset>,
    /// The sheet of paper as it lies folded, in place of the open one.
    pub folded: Option<FoldedPaper>,
    /// The fold whose arrows are drawn on it.
    pub arrows: Option<FoldArrows>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            theme: Theme::Print,
            face: PdfFace::Helvetica,
            grid: true,
            axes: true,
            labels: true,
            typeset: Vec::new(),
            folded: None,
            arrows: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScenePoint {
    pub label: String,
    pub position: Vec2,
    /// True for points that are constructed from other objects rather than placed freely.
    pub derived: bool,
    pub style: Style,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneLine {
    pub ends: [Vec2; 2],
    pub style: Style,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneCircle {
    pub center: Vec2,
    pub radius: f64,
    pub style: Style,
}

/// Arcs, sectors and function graphs, flattened to polylines. A `filled` path is closed and tinted.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenePath {
    pub runs: Vec<Vec<Vec2>>,
    pub filled: bool,
    pub style: Style,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScenePolygon {
    pub corners: Vec<Vec2>,
    pub style: Style,
}

/// The region of an inequality: closed outlines, filled by the even-odd rule and `strength` strong. As a `whole` they are
/// pieces that may lie over each other and are filled together.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneRegion {
    pub rings: Vec<Vec<Vec2>>,
    pub whole: bool,
    pub strength: f64,
    pub style: Style,
}

/// Short strokes that cover a region: the hatching of what the inequalities have in common, the crosses on the rest.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneTexture {
    pub strokes: Vec<[Vec2; 2]>,
    pub style: Style,
}

/// A piece of writing centred on `position` (or starting there, `from_left`), turned `rotation` radians
/// anticlockwise.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneText {
    /// The text object it is a line of, and where that stands.
    pub of: Option<(crate::ObjectId, Vec2)>,
    /// The line with its formulas, for a text that has them.
    pub tex: Option<String>,
    /// The name of an object, which is left out with those of the points.
    pub name: bool,
    pub position: Vec2,
    pub rotation: f64,
    pub text: String,
    pub from_left: bool,
    /// Whether it stands among letters of a formula.
    pub serif: bool,
    /// How much larger than usual it is written (a measurement's text size; 1 otherwise).
    pub scale: f64,
}

/// Everything an exporter draws, in world coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub min: Vec2,
    pub max: Vec2,
    pub regions: Vec<SceneRegion>,
    pub textures: Vec<SceneTexture>,
    pub points: Vec<ScenePoint>,
    pub lines: Vec<SceneLine>,
    pub circles: Vec<SceneCircle>,
    pub polygons: Vec<ScenePolygon>,
    pub paths: Vec<ScenePath>,
    pub texts: Vec<SceneText>,
    pub shapes: Vec<SceneShape>,
}

impl Scene {
    pub fn width(&self) -> f64 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f64 {
        self.max.y - self.min.y
    }
}

/// Builds the scene for `construction`, framing all defined points and circles with a margin.
pub fn build_scene(construction: &Construction) -> Result<Scene, GeometryError> {
    construction.validate()?;
    if construction.glue().is_some() {
        let mut scene = construction.glued_scene();
        crate::export_marks::add_marks(construction, &mut scene);
        return Ok(scene);
    }
    if construction.is_finite_plane() {
        let mut scene = construction.finite_scene();
        crate::export_marks::add_marks(construction, &mut scene);
        return Ok(scene);
    }
    let own = construction.own_plane();
    if let Some(mut scene) = own.and_then(|plane| plane.scene(construction)) {
        crate::export_marks::add_marks(construction, &mut scene);
        return Ok(scene);
    }
    if !matches!(
        construction.geometry.family,
        GeometryFamily::Euclidean
            | GeometryFamily::Minkowski
            | GeometryFamily::Origami
            | GeometryFamily::Affine
    ) {
        let mut scene = crate::export_curved::scene(construction);
        construction.export_copies(&mut scene, construction.view_map());
        crate::export_marks::add_marks(construction, &mut scene);
        return Ok(scene);
    }
    let positions = construction.positions();
    let straights = construction.straight_geometries();
    let circles = construction.circle_geometries();
    let arcs = construction.arc_geometries();
    let conics = construction.conic_geometries();
    let creases = construction.folded_parts();
    // Of paper that has been cut what is left of each stroke is drawn, and the points that are still there.
    let left = construction.cut_paper();

    let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut grow = |p: Vec2| {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    };
    for p in positions.values() {
        grow(*p);
    }
    construction
        .region_corners()
        .into_iter()
        .for_each(&mut grow);
    let shown = construction.objects.iter().filter(|o| !o.hidden);
    shown
        .filter_map(|o| construction.graph_area_frame(o.id))
        .flatten()
        .for_each(&mut grow);
    for (center, radius) in circles.values() {
        grow(*center + Vec2::new(*radius, *radius));
        grow(*center - Vec2::new(*radius, *radius));
    }
    for (center, radius, ..) in arcs.values() {
        grow(*center + Vec2::new(*radius, *radius));
        grow(*center - Vec2::new(*radius, *radius));
    }
    // Only closed conics frame the picture; open ones are cut to the frame below.
    for (id, run) in &conics {
        if matches!(
            construction.get(*id).map(|o| &o.kind),
            Some(ObjectKind::Ellipse { .. })
        ) && !construction.is_minkowski()
        {
            run.iter().for_each(|p| grow(*p));
        }
    }
    if !lo.is_finite() || !hi.is_finite() {
        lo = Vec2::new(-5.0, -4.0);
        hi = Vec2::new(5.0, 4.0);
    }
    // Margin of 10 %, and never thinner than 2 units so a single point still has a frame.
    // A kaleidoscope is seen by the tiles round the figure.
    let least = if construction.geometry.symmetry.is_some() {
        8.0
    } else {
        1.0
    };
    let pad_x = ((hi.x - lo.x) * 0.1).max(least);
    let pad_y = ((hi.y - lo.y) * 0.1).max(least);
    let (min, max) = (lo - Vec2::new(pad_x, pad_y), hi + Vec2::new(pad_x, pad_y));
    let (min, max) = crate::export_marks::with_texts(construction, min, max);

    let (areas, outlines, chosen) = graph_areas(construction, min, max);
    let mut scene = Scene {
        min,
        max,
        regions: [regions(construction, min, max), areas].concat(),
        textures: textures(construction, min, max),
        points: chosen,
        lines: Vec::new(),
        circles: Vec::new(),
        polygons: Vec::new(),
        paths: outlines,
        texts: Vec::new(),
        shapes: Vec::new(),
    };
    for object in construction.objects.iter().filter(|o| !o.hidden) {
        let style = || object.style.clone().unwrap_or_default();
        let label = || {
            object
                .label
                .clone()
                .unwrap_or_else(|| format!("P{}", object.id.0))
        };
        match &object.kind {
            kind if kind.is_point() => {
                let gone = left
                    .as_ref()
                    .is_some_and(|l| !l.points.contains(&object.id));
                if let Some(position) = positions.get(&object.id).filter(|_| !gone) {
                    scene.points.push(ScenePoint {
                        label: label(),
                        position: *position,
                        derived: !matches!(kind, ObjectKind::Point { .. }),
                        style: style(),
                    });
                }
            }
            _ if !object.folds.is_empty() || matches!(object.kind, ObjectKind::Repeat { .. }) => {
                // A crease that is folded for good: each part in its way.
                let own = creases.iter().filter(|(id, ..)| *id == object.id);
                for (_, way, parts) in own {
                    let style = way.map_or_else(style, |way| way.style(object.style.as_ref()));
                    let lines = parts.iter().map(|ends| SceneLine {
                        ends: *ends,
                        style: style.clone(),
                    });
                    scene.lines.extend(lines);
                }
            }
            _ if left
                .as_ref()
                .is_some_and(|l| l.strokes.contains_key(&object.id)) =>
            {
                if let Some(left) = &left {
                    let own = left.fills.iter().filter(|(id, _)| *id == object.id);
                    let rings: Vec<Vec<Vec2>> = own.map(|(_, ring)| ring.clone()).collect();
                    if !rings.is_empty() {
                        scene.regions.push(SceneRegion {
                            rings,
                            whole: true,
                            strength: 0.08,
                            style: style(),
                        });
                    }
                    scene.paths.push(ScenePath {
                        runs: left.strokes[&object.id].clone(),
                        filled: false,
                        style: style(),
                    });
                }
            }
            kind if kind.is_straight() => {
                if construction.is_zero_vector(object.id) {
                    if let Some((at, _)) = construction.vector_value(object.id) {
                        let size = (max.x - min.x).max(max.y - min.y) * 0.008;
                        scene
                            .paths
                            .push(crate::export_marks::zero_ring(at, size, style()));
                    }
                } else if let Some(g) = straights.get(&object.id) {
                    if let Some((t0, t1)) =
                        clip_parameters(g.origin, g.direction, g.min, g.max, min, max)
                    {
                        scene.lines.push(SceneLine {
                            ends: [g.origin + g.direction * t0, g.origin + g.direction * t1],
                            style: style(),
                        });
                        if object.style.as_ref().is_some_and(|st| st.arrow)
                            && matches!(object.kind, ObjectKind::Segment { .. })
                        {
                            // A vector: a filled head at the end.
                            let tip = g.origin + g.direction * t1;
                            let back = g.direction * (-1.0 / g.direction.length().max(1e-12));
                            let size = (max.x - min.x).max(max.y - min.y) * 0.035;
                            let side = Vec2::new(-back.y, back.x);
                            let base = tip + back * size;
                            scene.paths.push(ScenePath {
                                runs: vec![vec![
                                    tip,
                                    base + side * (size * 0.38),
                                    base - side * (size * 0.38),
                                    tip,
                                ]],
                                filled: true,
                                style: style(),
                            });
                        }
                    }
                }
            }
            // A circle of spacetime is a hyperbola, and is drawn as a run like other conics.
            kind if kind.is_circle() && !conics.contains_key(&object.id) => {
                if let Some((center, radius)) = circles.get(&object.id) {
                    scene.circles.push(SceneCircle {
                        center: *center,
                        radius: *radius,
                        style: style(),
                    });
                }
            }
            ObjectKind::Arc { .. } | ObjectKind::Sector { .. } | ObjectKind::Semicircle { .. } => {
                if let Some((center, radius, start, sweep)) = arcs.get(&object.id) {
                    let filled = matches!(object.kind, ObjectKind::Sector { .. });
                    let run = arc_run((*center, *radius, *start, *sweep), filled);
                    scene.paths.push(ScenePath {
                        runs: vec![run],
                        filled,
                        style: style(),
                    });
                }
            }
            ObjectKind::Ellipse { .. }
            | ObjectKind::Circle { .. }
            | ObjectKind::CircleCompass { .. }
            | ObjectKind::CircleThroughThree { .. }
            | ObjectKind::Hyperbola { .. }
            | ObjectKind::Parabola { .. }
            | ObjectKind::ConicFive { .. }
            | ObjectKind::ConicMatrix { .. }
            | ObjectKind::Locus { .. }
            | ObjectKind::Envelope { .. }
            | ObjectKind::Parametric { .. } => {
                if let Some(run) = conics.get(&object.id) {
                    let runs = runs_within(run, min, max);
                    if !runs.is_empty() {
                        scene.paths.push(ScenePath {
                            runs,
                            filled: false,
                            style: style(),
                        });
                    }
                }
            }
            ObjectKind::Function { .. } => {
                if let Some(runs) = function_runs(construction, object.id, min, max) {
                    scene.paths.push(ScenePath {
                        runs,
                        filled: false,
                        style: style(),
                    });
                }
            }
            ObjectKind::Implicit { .. } => {
                if let Some(runs) = implicit_runs(construction, object.id, min, max) {
                    scene.paths.push(ScenePath {
                        runs,
                        filled: false,
                        style: style(),
                    });
                }
            }
            ObjectKind::Polygon { vertices } => {
                let corners: Option<Vec<Vec2>> = vertices
                    .iter()
                    .map(|id| positions.get(id).copied())
                    .collect();
                if let Some(corners) = corners {
                    scene.polygons.push(ScenePolygon {
                        corners,
                        style: style(),
                    });
                }
            }
            _ => {}
        }
    }
    construction.export_copies(&mut scene, crate::view::ViewMap::PLAIN);
    crate::export_marks::add_marks(construction, &mut scene);
    Ok(scene)
}

/// The graph of a function within a frame.
pub(crate) fn function_runs(
    construction: &Construction,
    id: ObjectId,
    min: Vec2,
    max: Vec2,
) -> Option<Vec<Vec<Vec2>>> {
    let samples = construction.function_samples(id, min.x, max.x, 600).ok()?;
    // Break the graph at undefined values and at jumps (poles), so no line crosses them.
    let limit = (max.y - min.y) * 4.0;
    let mut runs: Vec<Vec<Vec2>> = vec![Vec::new()];
    for (x, y) in samples {
        let breaks = !y.is_finite()
            || runs
                .last()
                .and_then(|r| r.last())
                .is_some_and(|p: &Vec2| (p.y - y).abs() > limit);
        if breaks && !runs.last().is_some_and(Vec::is_empty) {
            runs.push(Vec::new());
        }
        if y.is_finite() {
            runs.last_mut().expect("a run exists").push(Vec2::new(x, y));
        }
    }
    runs.retain(|r| r.len() > 1);
    Some(runs)
}

/// How many cells a picture is cut into, each way, to follow an equation or an inequality.
const CELLS: (usize, usize) = (160, 160);

/// The curve of an equation within a frame, piece by piece.
pub(crate) fn implicit_runs(
    construction: &Construction,
    id: ObjectId,
    min: Vec2,
    max: Vec2,
) -> Option<Vec<Vec<Vec2>>> {
    let runs = construction.implicit_runs(id, (min, max), CELLS).ok()?;
    (!runs.is_empty()).then_some(runs)
}

/// How strongly what lies under a graph, or between two, is filled.
const AREA: f64 = 0.22;
/// How many places a picture is wide for the outline of such a region.
const AREA_COLUMNS: usize = 600;
/// How large the points are whose heights a sum takes.
const CHOSEN: f64 = 2.5;

/// The regions under graphs, above the axis and below it in two colours, and the lines at their ends or round the strips of
/// a sum.
fn graph_areas(
    construction: &Construction,
    min: Vec2,
    max: Vec2,
) -> (Vec<SceneRegion>, Vec<ScenePath>, Vec<ScenePoint>) {
    let (mut fills, mut lines, mut chosen) = (Vec::new(), Vec::new(), Vec::new());
    for object in construction.objects.iter().filter(|o| !o.hidden) {
        let Some(drawn) = construction.graph_area(object.id, (min, max), AREA_COLUMNS) else {
            continue;
        };
        let own = object.style.clone().unwrap_or_default();
        chosen.extend(drawn.chosen.iter().map(|position| ScenePoint {
            label: String::new(),
            position: *position,
            derived: false,
            style: Style {
                point_size: Some(CHOSEN),
                name_hidden: true,
                ..own.clone()
            },
        }));
        for below in [false, true] {
            let mut style = own.clone();
            if below {
                let taken = own.color.as_deref() == Some(LEFT_OUT);
                style.color = (!taken).then(|| LEFT_OUT.to_string());
            }
            let rings: Vec<Vec<Vec2>> = (drawn.pieces.iter())
                .filter(|(lies, _)| *lies == below)
                .map(|(_, ring)| ring.clone())
                .collect();
            if rings.is_empty() {
                continue;
            }
            if drawn.strips {
                let closed = |ring: &Vec<Vec2>| ring.iter().chain(ring.first()).copied().collect();
                lines.push(ScenePath {
                    runs: rings.iter().map(closed).collect(),
                    filled: false,
                    style: Style {
                        width: Some(style.width.unwrap_or(1.0)),
                        ..style.clone()
                    },
                });
            }
            fills.push(SceneRegion {
                rings,
                whole: true,
                strength: AREA * style.opacity.unwrap_or(1.0),
                style,
            });
        }
        if !drawn.ends.is_empty() {
            lines.push(ScenePath {
                runs: drawn.ends.iter().map(|end| end.to_vec()).collect(),
                filled: false,
                style: Style {
                    width: Some(own.width.unwrap_or(1.2)),
                    ..own
                },
            });
        }
    }
    (fills, lines, chosen)
}

/// Every inequality faintly.
fn regions(construction: &Construction, min: Vec2, max: Vec2) -> Vec<SceneRegion> {
    let filled = |id: ObjectId| {
        let rings = construction.region(&[id], (min, max), CELLS).ok()?;
        let style = construction.get(id)?.style.clone().unwrap_or_default();
        (!rings.is_empty()).then_some(SceneRegion {
            rings,
            whole: false,
            strength: 0.05 * style.opacity.unwrap_or(1.0),
            style,
        })
    };
    let ids = construction.shown_inequalities();
    ids.into_iter().filter_map(filled).collect()
}

/// The colour of the crosses on what a system of inequalities leaves out.
pub const LEFT_OUT: &str = "#fc6255";
/// How many strokes of the hatching are as wide apart as the picture.
const HATCHES: f64 = 90.0;

/// What the inequalities have in common is hatched, and the rest crossed out.
fn textures(construction: &Construction, min: Vec2, max: Vec2) -> Vec<SceneTexture> {
    let ids = construction.shown_inequalities();
    let gap = (max.x - min.x) / HATCHES;
    let made = if ids.is_empty() {
        None
    } else {
        construction
            .region_texture(&ids, (min, max), CELLS, gap)
            .ok()
    };
    let Some(made) = made else {
        return Vec::new();
    };
    // The hatching has the colour the inequalities share, if they do.
    let color = |id: &ObjectId| construction.get(*id)?.style.as_ref()?.color.clone();
    let shared = color(&ids[0]).filter(|c| ids.iter().all(|id| color(id).as_ref() == Some(c)));
    let thin = |color, opacity| Style {
        color,
        width: Some(1.2),
        opacity: Some(opacity),
        ..Style::default()
    };
    let reach = gap * crate::region::CROSS_REACH;
    let (up, down) = (Vec2::new(reach, reach), Vec2::new(reach, -reach));
    let crosses = made.crosses.iter();
    [
        (made.hatching, thin(shared, 0.45)),
        (
            crosses
                .flat_map(|m| [[*m - up, *m + up], [*m - down, *m + down]])
                .collect(),
            thin(Some(LEFT_OUT.into()), 0.6),
        ),
    ]
    .into_iter()
    .filter(|(strokes, _)| !strokes.is_empty())
    .map(|(strokes, style)| SceneTexture { strokes, style })
    .collect()
}

/// An arc as a polyline; a sector's also runs from and back to the centre.
pub(crate) fn arc_run(arc: (Vec2, f64, f64, f64), sector: bool) -> Vec<Vec2> {
    let (center, radius, start, sweep) = arc;
    let steps = 96;
    let mut run: Vec<Vec2> = (0..=steps)
        .map(|i| {
            let angle = start + sweep * f64::from(i) / f64::from(steps);
            center + Vec2::new(angle.cos(), angle.sin()) * radius
        })
        .collect();
    if sector {
        run.insert(0, center);
        run.push(center);
    }
    run
}

/// Open branches run off to infinity: keeps what lies within a generous margin of the frame.
pub(crate) fn runs_within(run: &[Vec2], min: Vec2, max: Vec2) -> Vec<Vec<Vec2>> {
    let (w, h) = (max.x - min.x, max.y - min.y);
    let inside =
        |p: &Vec2| p.x > min.x - w && p.x < max.x + w && p.y > min.y - h && p.y < max.y + h;
    let mut runs: Vec<Vec<Vec2>> = Vec::new();
    let mut open = false;
    for p in run {
        if inside(p) {
            if !open {
                runs.push(Vec::new());
                open = true;
            }
            runs.last_mut().expect("a run exists").push(*p);
        } else {
            open = false;
        }
    }
    runs
}

/// Liang–Barsky: the parameter range of `origin + t * direction` (limited to `min..=max`) inside the rectangle.
pub(crate) fn clip_parameters(
    origin: Vec2,
    direction: Vec2,
    min: f64,
    max: f64,
    lo: Vec2,
    hi: Vec2,
) -> Option<(f64, f64)> {
    let (mut t0, mut t1) = (min, max);
    for (p, q) in [
        (-direction.x, origin.x - lo.x),
        (direction.x, hi.x - origin.x),
        (-direction.y, origin.y - lo.y),
        (direction.y, hi.y - origin.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t0 <= t1 && t0.is_finite() && t1.is_finite()).then_some((t0, t1))
}

/// A readable grid step (1, 2 or 5 times a power of ten) giving roughly ten divisions across `span`.
fn grid_step(span: f64) -> f64 {
    let raw = (span / 10.0).max(f64::MIN_POSITIVE);
    let magnitude = 10f64.powf(raw.log10().floor());
    let normalized = raw / magnitude;
    magnitude
        * if normalized < 1.5 {
            1.0
        } else if normalized < 3.5 {
            2.0
        } else if normalized < 7.5 {
            5.0
        } else {
            10.0
        }
}

fn grid_values(from: f64, to: f64, step: f64) -> impl Iterator<Item = f64> {
    let first = (from / step).ceil() as i64;
    let last = (to / step).floor() as i64;
    (first..=last).take(2_000).map(move |i| i as f64 * step)
}

fn num(value: f64) -> String {
    let text = format!("{value:.3}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".into()
    } else {
        trimmed.into()
    }
}

struct Palette {
    background: &'static str,
    grid: &'static str,
    axis: &'static str,
    ink: &'static str,
    text: &'static str,
}

fn palette(theme: Theme) -> Palette {
    match theme {
        Theme::Print => Palette {
            background: "#ffffff",
            grid: "#e4e4e4",
            axis: "#8c8c8c",
            ink: "#111111",
            text: "#222222",
        },
        Theme::Universe => Palette {
            background: "#000000",
            grid: "#1b1b1b",
            axis: "#5a5a5a",
            ink: "#ffffff",
            text: "#d0d0d0",
        },
        // White paper, as every export is; only the objects take Manim's colours (manim_tone).
        Theme::Manim => Palette {
            background: "#ffffff",
            grid: "#e4e4e4",
            axis: "#8c8c8c",
            ink: "#111111",
            text: "#222222",
        },
    }
}

/// The colour a Manim export gives an object of this kind when it has none of its own: the roles of `MANIM_TONES`
/// in `apps/web/src/lib/palette.ts` (brick-red circles, jade lines and polygons, amber points), in darker shades
/// that read on white paper; vectors are lavender, like the arrows of the videos.
fn manim_tone(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "point_on" | "offset" => "#c8711a",
        "midpoint" | "center" | "antipode" | "pole" | "intersection" | "point_at_infinity"
        | "conic_pole" | "harmonic_conjugate" | "projective_image" | "inversion"
        | "triangle_centre" | "perspectivity" | "involution" | "reflect" | "rotate" | "boost"
        | "translate" | "dilate" | "angle" | "line_angle" => "#b8862a",
        "perpendicular"
        | "parallel"
        | "limiting_parallel"
        | "common_perpendicular"
        | "horocycle"
        | "hypercycle"
        | "perpendicular_bisector"
        | "angle_bisector"
        | "tangent"
        | "tangent_at"
        | "polar"
        | "conic_polar"
        | "null_line"
        | "fold" => "#2e9a78",
        "circle"
        | "circle_radius"
        | "circle_through_three"
        | "circle_compass"
        | "arc"
        | "sector"
        | "semicircle" => "#b03c22",
        "ellipse" | "hyperbola" | "parabola" | "conic_five" | "conic_matrix" => "#8a4f78",
        "polygon" => "#1e8a66",
        "function" | "implicit" => "#a8781f",
        "locus" | "envelope" => "#6d64b8",
        "line" | "segment" | "ray" => "#1e8a66",
        "vector" => "#6d64b8",
        "point" => "#c8711a",
        _ => return None,
    })
}

/// The scene to export: in the Manim theme, objects without a colour of their own take their kind's.
fn scene_for(construction: &Construction, options: &ExportOptions) -> Result<Scene, GeometryError> {
    let build = |c: &Construction| {
        let mut scene = match &options.folded {
            Some(paper) => crate::export_folded::scene(c, paper, options.theme),
            None => build_scene(c),
        }?;
        if let Some(arrows) = &options.arrows {
            crate::fold_arrows::add(c, arrows, options.theme, &mut scene);
        }
        if let (true, Some(PlaneConfig::Affine(plane))) = (options.grid, c.geometry.plane) {
            // The grid of an affine plane goes along its arrows: it is strokes of the picture, under all the others.
            let span = scene.width().max(scene.height());
            let step = grid_step(span / plane.u.length().min(plane.v.length()));
            let ruling = SceneTexture {
                strokes: plane.ruling(scene.min, scene.max, step),
                style: Style {
                    color: Some(palette(options.theme).grid.into()),
                    width: Some(1.0),
                    ..Style::default()
                },
            };
            scene.textures.insert(0, ruling);
        }
        Ok(scene)
    };
    if options.theme != Theme::Manim {
        return build(construction);
    }
    let fixed: std::collections::HashSet<crate::ObjectId> = construction
        .constraints
        .iter()
        .filter_map(|c| match c {
            crate::constraints::Constraint::Fixed { point, .. } => Some(*point),
            _ => None,
        })
        .collect();
    let mut toned = construction.clone();
    for object in &mut toned.objects {
        if object.style.as_ref().is_some_and(|s| s.color.is_some()) {
            continue;
        }
        let kind = serde_json::to_value(&object.kind)
            .ok()
            .and_then(|v| v.get("type").and_then(|t| t.as_str()).map(str::to_owned));
        let tone = if fixed.contains(&object.id) {
            Some("#c0392b")
        } else {
            kind.as_deref().and_then(manim_tone)
        };
        if let Some(color) = tone {
            object.style = Some(Style {
                color: Some(color.into()),
                ..object.style.clone().unwrap_or_default()
            });
        }
    }
    build(&toned)
}

/// Colour with `opacity` blended toward `background` (for formats without transparency).
fn blended(style: &Style, fallback: &str, background: &str) -> String {
    let hex = |h: &str| -> [f64; 3] {
        let c = |i: usize| f64::from(u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0));
        [c(1), c(3), c(5)]
    };
    let ink = style.rgb().map_or_else(
        || hex(fallback),
        |c| [c[0] * 255.0, c[1] * 255.0, c[2] * 255.0],
    );
    let back = hex(background);
    let a = style.opacity.unwrap_or(1.0);
    let mix = |i: usize| (ink[i] * a + back[i] * (1.0 - a)).round() as u8;
    format!("#{:02x}{:02x}{:02x}", mix(0), mix(1), mix(2))
}

/// SVG stroke attributes for a style over the theme's ink colour.
fn svg_stroke(style: &Style, ink: &str, base_width: f64) -> String {
    let width = style.width.unwrap_or(base_width);
    let mut out = format!(
        " stroke=\"{}\" stroke-width=\"{}\"",
        style.color.as_deref().unwrap_or(ink),
        num(width)
    );
    let pattern = style.dash.pattern();
    if !pattern.is_empty() {
        let list: Vec<String> = pattern.iter().map(|v| num(v * width)).collect();
        out.push_str(&format!(" stroke-dasharray=\"{}\"", list.join(" ")));
    }
    if let Some(opacity) = style.opacity {
        out.push_str(&format!(" stroke-opacity=\"{}\"", num(opacity)));
    }
    out
}

fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Only the Euclidean plane and spacetime have a square grid and axes, on screen and on paper.
fn options_for(construction: &Construction, options: &ExportOptions) -> ExportOptions {
    let flat = matches!(
        construction.geometry.family,
        GeometryFamily::Euclidean | GeometryFamily::Minkowski
    );
    ExportOptions {
        grid: options.grid && flat,
        axes: options.axes && flat,
        ..options.clone()
    }
}

/// SVG, 1200 px wide, fully self-contained.
pub fn to_svg(
    construction: &Construction,
    options: &ExportOptions,
) -> Result<String, GeometryError> {
    let mut scene = scene_for(construction, options)?;
    let options = &options_for(construction, options);
    let colors = palette(options.theme);
    const WIDTH: f64 = 1200.0;
    const TEXT: f64 = 15.0;
    let scale = WIDTH / scene.width();
    scene.typeset(&options.typeset, TEXT / scale);
    let height = (scene.height() * scale).round().max(1.0);
    let x = |v: f64| (v - scene.min.x) * scale;
    let y = |v: f64| (scene.max.y - v) * scale;

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n<defs><clipPath id=\"frame\"><rect width=\"{w}\" height=\"{h}\"/></clipPath></defs>\n<rect width=\"{w}\" height=\"{h}\" fill=\"{bg}\"/>\n<g clip-path=\"url(#frame)\" fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\n",
        w = num(WIDTH),
        h = num(height),
        bg = colors.background
    );
    if options.grid {
        let step = grid_step(scene.width().max(scene.height()));
        svg.push_str(&format!(
            "<g stroke=\"{}\" stroke-width=\"1\">",
            colors.grid
        ));
        for gx in grid_values(scene.min.x, scene.max.x, step) {
            svg.push_str(&format!(
                "<line x1=\"{0}\" y1=\"0\" x2=\"{0}\" y2=\"{1}\"/>",
                num(x(gx)),
                num(height)
            ));
        }
        for gy in grid_values(scene.min.y, scene.max.y, step) {
            svg.push_str(&format!(
                "<line x1=\"0\" y1=\"{0}\" x2=\"{1}\" y2=\"{0}\"/>",
                num(y(gy)),
                num(WIDTH)
            ));
        }
        svg.push_str("</g>\n");
    }
    if options.axes {
        svg.push_str(&format!(
            "<g stroke=\"{}\" stroke-width=\"1.4\">",
            colors.axis
        ));
        if scene.min.y <= 0.0 && scene.max.y >= 0.0 {
            svg.push_str(&format!(
                "<line x1=\"0\" y1=\"{0}\" x2=\"{1}\" y2=\"{0}\"/>",
                num(y(0.0)),
                num(WIDTH)
            ));
        }
        if scene.min.x <= 0.0 && scene.max.x >= 0.0 {
            svg.push_str(&format!(
                "<line x1=\"{0}\" y1=\"0\" x2=\"{0}\" y2=\"{1}\"/>",
                num(x(0.0)),
                num(height)
            ));
        }
        svg.push_str("</g>\n");
    }
    svg.push_str("<g>\n");
    for region in &scene.regions {
        let path: String = region
            .rings
            .iter()
            .map(|ring| {
                let points: Vec<String> = ring
                    .iter()
                    .map(|p| format!("{} {}", num(x(p.x)), num(y(p.y))))
                    .collect();
                format!("M{}Z", points.join("L"))
            })
            .collect();
        svg.push_str(&format!(
            "<path d=\"{path}\" fill=\"{}\" fill-opacity=\"{}\" fill-rule=\"{}\"/>\n",
            region.style.color.as_deref().unwrap_or(colors.ink),
            num(region.strength),
            if region.whole { "nonzero" } else { "evenodd" }
        ));
    }
    for texture in &scene.textures {
        let path: String = texture
            .strokes
            .iter()
            .map(|[a, b]| {
                format!(
                    "M{} {}L{} {}",
                    num(x(a.x)),
                    num(y(a.y)),
                    num(x(b.x)),
                    num(y(b.y))
                )
            })
            .collect();
        svg.push_str(&format!(
            "<path class=\"texture\" d=\"{path}\" fill=\"none\"{}/>\n",
            svg_stroke(&texture.style, colors.ink, 1.2)
        ));
    }
    for polygon in &scene.polygons {
        let points: Vec<String> = polygon
            .corners
            .iter()
            .map(|p| format!("{},{}", num(x(p.x)), num(y(p.y))))
            .collect();
        let fill = polygon.style.color.as_deref().unwrap_or(colors.ink);
        svg.push_str(&format!(
            "<polygon points=\"{}\" fill=\"{}\" fill-opacity=\"0.08\"{}/>\n",
            points.join(" "),
            fill,
            svg_stroke(&polygon.style, colors.ink, 2.0)
        ));
    }
    for line in &scene.lines {
        let [a, b] = line.ends;
        svg.push_str(&format!(
            "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{}/>\n",
            num(x(a.x)),
            num(y(a.y)),
            num(x(b.x)),
            num(y(b.y)),
            svg_stroke(&line.style, colors.ink, 2.0)
        ));
    }
    for circle in &scene.circles {
        svg.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"{}/>\n",
            num(x(circle.center.x)),
            num(y(circle.center.y)),
            num(circle.radius * scale),
            svg_stroke(&circle.style, colors.ink, 2.0)
        ));
    }
    for path in &scene.paths {
        for run in &path.runs {
            let points: Vec<String> = run
                .iter()
                .map(|p| format!("{},{}", num(x(p.x)), num(y(p.y))))
                .collect();
            let fill = if path.filled {
                format!(
                    " fill=\"{}\" fill-opacity=\"0.08\"",
                    path.style.color.as_deref().unwrap_or(colors.ink)
                )
            } else {
                String::new()
            };
            let tag = if path.filled { "polygon" } else { "polyline" };
            svg.push_str(&format!(
                "<{tag} points=\"{}\"{}{}/>\n",
                points.join(" "),
                fill,
                svg_stroke(&path.style, colors.ink, 2.0)
            ));
        }
    }
    svg.push_str("</g>\n");
    for point in &scene.points {
        let (px, py) = (x(point.position.x), y(point.position.y));
        let ink = point.style.color.as_deref().unwrap_or(colors.ink);
        let fill = if point.derived {
            colors.background
        } else {
            ink
        };
        let opacity = point
            .style
            .opacity
            .map_or(String::new(), |o| format!(" opacity=\"{}\"", num(o)));
        svg.push_str(&format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"2\"{}/>\n",
            num(px),
            num(py),
            num(point.style.point_size.unwrap_or(if point.derived { 4.0 } else { 4.5 })),
            fill,
            ink,
            opacity
        ));
        if options.labels && !point.style.name_hidden {
            let [right, down] = point.style.name_offset.unwrap_or_default();
            svg.push_str(&format!(
                "<text x=\"{}\" y=\"{}\" font-family=\"Helvetica, Arial, sans-serif\" font-size=\"16\" fill=\"{}\" stroke=\"none\">{}</text>\n",
                num(px + 9.0 + right),
                num(py - 9.0 + down),
                colors.text,
                escape_xml(&point.label)
            ));
        }
    }
    for text in scene.texts.iter().filter(|t| options.labels || !t.name) {
        let (tx, ty) = (x(text.position.x), y(text.position.y));
        let turn = if text.rotation == 0.0 {
            String::new()
        } else {
            format!(
                " transform=\"rotate({} {} {})\"",
                num(-text.rotation.to_degrees()),
                num(tx),
                num(ty)
            )
        };
        svg.push_str(&format!(
            "<text x=\"{}\" y=\"{}\" text-anchor=\"{}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"{}\" fill=\"{}\" stroke=\"none\"{}>{}</text>\n",
            num(tx),
            num(ty),
            if text.from_left { "start" } else { "middle" },
            if text.serif {
                "Times New Roman, Times, serif"
            } else {
                "Helvetica, Arial, sans-serif"
            },
            num(TEXT * text.scale),
            colors.text,
            turn,
            escape_xml(&text.text)
        ));
    }
    for (k, shape) in scene.shapes.iter().enumerate() {
        let (left, top) = (x(shape.corner.x), y(shape.corner.y));
        let at = |[u, v]: [f64; 2]| format!("{} {}", num(left + u * TEXT), num(top + v * TEXT));
        let d: Vec<String> = shape
            .outline
            .iter()
            .map(|stroke| match *stroke {
                Stroke::Move(p) => format!("M{}", at(p)),
                Stroke::Line(p) => format!("L{}", at(p)),
                Stroke::Curve([a, b, p]) => format!("C{} {} {}", at(a), at(b), at(p)),
                Stroke::Close => "Z".into(),
            })
            .collect();
        let clip = shape.clip.map_or_else(String::new, |[u, v, w, h]| {
            svg.push_str(&format!(
                "<clipPath id=\"formula{k}\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/></clipPath>\n",
                num(left + u * TEXT),
                num(top + v * TEXT),
                num(w * TEXT),
                num(h * TEXT)
            ));
            format!(" clip-path=\"url(#formula{k})\"")
        });
        svg.push_str(&format!(
            "<path d=\"{}\" fill=\"{}\" stroke=\"none\"{clip}/>\n",
            d.concat(),
            shape.color.as_deref().unwrap_or(colors.text)
        ));
    }
    svg.push_str("</g>\n</svg>");
    Ok(svg)
}

fn escape_latex(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '$' => out.push_str("\\$"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '%' => out.push_str("\\%"),
            '^' => out.push_str("\\textasciicircum{}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '°' => out.push_str("$^\\circ$"),
            '−' => out.push_str("$-$"),
            '∞' => out.push_str("$\\infty$"),
            'ℓ' => out.push_str("$\\ell$"),
            'λ' => out.push_str("$\\lambda$"),
            '·' => out.push_str("$\\cdot$"),
            '²' => out.push_str("$^2$"),
            '³' => out.push_str("$^3$"),
            '∠' => out.push_str("$\\angle$"),
            '⊥' => out.push_str("$\\perp$"),
            '≤' => out.push_str("$\\le$"),
            '≥' => out.push_str("$\\ge$"),
            '≠' => out.push_str("$\\ne$"),
            '≈' => out.push_str("$\\approx$"),
            '₀'..='₉' => out.push_str(&format!("$_{}$", c as u32 - '₀' as u32)),
            'α' => out.push_str("$\\alpha$"),
            'β' => out.push_str("$\\beta$"),
            'γ' => out.push_str("$\\gamma$"),
            'π' => out.push_str("$\\pi$"),
            'Δ' => out.push_str("$\\Delta$"),
            c => out.push(c),
        }
    }
    out
}

/// TikZ picture in world coordinates, scaled to fit about 12 cm by 16 cm. Needs only the `tikz` package.
pub fn to_tikz(
    construction: &Construction,
    options: &ExportOptions,
) -> Result<String, GeometryError> {
    let scene = scene_for(construction, options)?;
    Ok(write_tikz(&scene, &options_for(construction, options)))
}

pub(crate) fn write_tikz(scene: &Scene, options: &ExportOptions) -> String {
    let unit = (12.0 / scene.width()).min(16.0 / scene.height());
    let pair = |p: Vec2| format!("({},{})", num(p.x), num(p.y));
    let universe = options.theme == Theme::Universe;
    let mut out = String::new();
    out.push_str("% Generated by PnM. Requires \\usepackage{tikz}.\n");
    out.push_str(&format!(
        "\\begin{{tikzpicture}}[x={}cm,y={}cm,line cap=round,line join=round,font=\\small]\n",
        num(unit),
        num(unit)
    ));
    out.push_str(&format!(
        "  \\clip {} rectangle {};\n",
        pair(scene.min),
        pair(scene.max)
    ));
    if universe {
        out.push_str(&format!(
            "  \\fill[black] {} rectangle {};\n  \\color{{white}}\n",
            pair(scene.min),
            pair(scene.max)
        ));
    }
    let (grid_color, axis_color) = if universe {
        ("white!12", "white!40")
    } else {
        ("black!12", "black!45")
    };
    if options.grid {
        let step = grid_step(scene.width().max(scene.height()));
        out.push_str(&format!(
            "  \\draw[{grid_color},very thin,step={}] {} grid {};\n",
            num(step),
            pair(Vec2::new(
                (scene.min.x / step).floor() * step,
                (scene.min.y / step).floor() * step
            )),
            pair(scene.max)
        ));
    }
    if options.axes {
        out.push_str(&format!(
            "  \\draw[{axis_color}] ({},0) -- ({},0);\n  \\draw[{axis_color}] (0,{}) -- (0,{});\n",
            num(scene.min.x),
            num(scene.max.x),
            num(scene.min.y),
            num(scene.max.y)
        ));
    }
    for region in &scene.regions {
        let color = region.style.rgb().map_or(".".to_string(), tikz_color);
        let rings: Vec<String> = region
            .rings
            .iter()
            .map(|ring| {
                let points: Vec<String> = ring.iter().map(|p| pair(*p)).collect();
                format!("{} -- cycle", points.join(" -- "))
            })
            .collect();
        out.push_str(&format!(
            "  \\fill[fill={color},fill opacity={},{} rule] {};\n",
            num(region.strength),
            if region.whole { "nonzero" } else { "even odd" },
            rings.join(" ")
        ));
    }
    for texture in &scene.textures {
        let strokes: Vec<String> = texture
            .strokes
            .iter()
            .map(|[a, b]| format!("{} -- {}", pair(*a), pair(*b)))
            .collect();
        out.push_str(&format!(
            "  \\draw[{}] {};\n",
            tikz_style(&texture.style),
            strokes.join(" ")
        ));
    }
    for polygon in &scene.polygons {
        let path: Vec<String> = polygon.corners.iter().map(|p| pair(*p)).collect();
        out.push_str(&format!(
            "  \\filldraw[fill=.,fill opacity=0.08,{}] {} -- cycle;\n",
            tikz_style(&polygon.style),
            path.join(" -- ")
        ));
    }
    for line in &scene.lines {
        out.push_str(&format!(
            "  \\draw[{}] {} -- {};\n",
            tikz_style(&line.style),
            pair(line.ends[0]),
            pair(line.ends[1])
        ));
    }
    for circle in &scene.circles {
        out.push_str(&format!(
            "  \\draw[{}] {} circle ({});\n",
            tikz_style(&circle.style),
            pair(circle.center),
            num(circle.radius)
        ));
    }
    for path in &scene.paths {
        for run in &path.runs {
            let points: Vec<String> = run.iter().map(|p| pair(*p)).collect();
            if path.filled {
                out.push_str(&format!(
                    "  \\filldraw[fill=.,fill opacity=0.08,{}] {} -- cycle;\n",
                    tikz_style(&path.style),
                    points.join(" -- ")
                ));
            } else {
                out.push_str(&format!(
                    "  \\draw[{}] {};\n",
                    tikz_style(&path.style),
                    points.join(" -- ")
                ));
            }
        }
    }
    for point in &scene.points {
        let fill = match (point.derived, universe) {
            (true, true) => "black",
            (true, false) => "white",
            _ => ".",
        };
        out.push_str(&format!(
            "  \\filldraw[fill={fill}] {} circle (1.8pt)",
            pair(point.position)
        ));
        if options.labels && !point.style.name_hidden {
            let [right, down] = point.style.name_offset.unwrap_or_default();
            out.push_str(&format!(
                " node[above right{}] {{{}}}",
                if (right, down) == (0.0, 0.0) {
                    String::new()
                } else {
                    format!(
                        ", xshift={}pt, yshift={}pt",
                        num(right * PDF_SCALE),
                        num(-down * PDF_SCALE)
                    )
                },
                escape_latex(&point.label)
            ));
        }
        out.push_str(";\n");
    }
    for text in scene.texts.iter().filter(|t| options.labels || !t.name) {
        out.push_str(&format!(
            "  \\node[{}{}rotate={}] at {} {{{}}};\n",
            if text.from_left { "anchor=west, " } else { "" },
            if text.scale == 1.0 {
                String::new()
            } else {
                format!("scale={}, ", num(text.scale))
            },
            num(text.rotation.to_degrees()),
            pair(text.position),
            text.tex.as_ref().map_or_else(
                || escape_latex(&text.text),
                |line| latex_line(line, escape_latex)
            )
        ));
    }
    out.push_str("\\end{tikzpicture}\n");
    out
}

fn tikz_color(color: [f64; 3]) -> String {
    let [r, g, b] = color.map(|v| (v * 255.0).round());
    format!("{{rgb,255:red,{r};green,{g};blue,{b}}}")
}

/// TikZ options for a style; the default is the `thick` look.
fn tikz_style(style: &Style) -> String {
    let mut options = vec![match style.width {
        Some(width) => format!("line width={}pt", num(width * 0.4)),
        None => "thick".to_string(),
    }];
    if let Some(color) = style.rgb() {
        options.push(format!("draw={}", tikz_color(color)));
    }
    let pattern = style.dash.pattern();
    if !pattern.is_empty() {
        let unit = style.width.unwrap_or(2.0) * 0.4;
        let parts: Vec<String> = pattern
            .iter()
            .enumerate()
            .map(|(i, v)| {
                format!(
                    "{} {}pt",
                    if i % 2 == 0 { "on" } else { "off" },
                    num(v * unit)
                )
            })
            .collect();
        options.push(format!("dash pattern={}", parts.join(" ")));
    }
    if let Some(opacity) = style.opacity {
        options.push(format!("draw opacity={}", num(opacity)));
    }
    options.join(",")
}

/// Writes out the few signs of measurements that the chosen font has no glyph for.
pub(crate) fn pdf_writable(text: &str, font: Option<&crate::pdf_font::TrueType>) -> String {
    let has = |c: char| match font {
        Some(font) => font.glyph(c) != 0,
        None => c.is_ascii() || ('\u{a0}'..='\u{ff}').contains(&c),
    };
    text.chars()
        .map(|c| match c {
            c if has(c) => c.to_string(),
            '−' => "-".into(),
            '∞' => "inf".into(),
            'ℓ' => "l".into(),
            'λ' => "cr".into(),
            // A question mark in a text means that a value is missing, so these are spelt out.
            '∠' => "angle ".into(),
            '⊥' => " perp. ".into(),
            '≤' => "<=".into(),
            '≥' => ">=".into(),
            '≠' => "!=".into(),
            '≈' => "~".into(),
            '₀'..='₉' => (c as u32 - '₀' as u32).to_string(),
            'α' => "alpha".into(),
            'β' => "beta".into(),
            'γ' => "gamma".into(),
            'π' => "pi".into(),
            'Δ' => "Delta ".into(),
            c => c.to_string(),
        })
        .collect()
}

fn pdf_text(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
            // WinAnsiEncoding covers Latin-1, so accents and the degree sign survive.
            c if ('\u{a0}'..='\u{ff}').contains(&c) => out.push_str(&format!("\\{:03o}", c as u32)),
            _ => out.push('?'),
        }
    }
    out
}

/// A one-page vector PDF (PDF 1.4, a built-in font for labels, no embedded resources).
pub fn to_pdf(
    construction: &Construction,
    options: &ExportOptions,
) -> Result<Vec<u8>, GeometryError> {
    let scene = scene_for(construction, options)?;
    Ok(write_pdf(scene, &options_for(construction, options), None))
}

/// The same PDF with `font` embedded and used for the labels (any character the font has).
pub fn to_pdf_embedded(
    construction: &Construction,
    options: &ExportOptions,
    font: &crate::pdf_font::TrueType,
) -> Result<Vec<u8>, GeometryError> {
    let scene = scene_for(construction, options)?;
    let options = &options_for(construction, options);
    Ok(write_pdf(scene, options, Some(font)))
}

pub(crate) fn write_pdf(
    mut scene: Scene,
    options: &ExportOptions,
    font: Option<&crate::pdf_font::TrueType>,
) -> Vec<u8> {
    let mut used: std::collections::BTreeMap<u16, i32> = std::collections::BTreeMap::new();
    let colors = palette(options.theme);
    let margin = 20.0;
    let scale = (480.0 / scene.width()).min(720.0 / scene.height());
    /// The size of the letters of a text.
    const SIZE: f64 = 9.5;
    scene.typeset(&options.typeset, SIZE / scale);
    let (w, h) = (scene.width() * scale, scene.height() * scale);
    let x = |v: f64| margin + (v - scene.min.x) * scale;
    let y = |v: f64| margin + (v - scene.min.y) * scale;
    let rgb = |hex: &str| {
        let channel =
            |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
        format!(
            "{} {} {}",
            num(channel(1)),
            num(channel(3)),
            num(channel(5))
        )
    };

    let mut c = String::new();
    c.push_str(&format!(
        "{} rg 0 0 {} {} re f\n",
        rgb(colors.background),
        num(w + 2.0 * margin),
        num(h + 2.0 * margin)
    ));
    c.push_str(&format!(
        "q {} {} {} {} re W n\n",
        num(margin),
        num(margin),
        num(w),
        num(h)
    ));
    if options.grid {
        let step = grid_step(scene.width().max(scene.height()));
        c.push_str(&format!("{} RG 0.4 w\n", rgb(colors.grid)));
        for gx in grid_values(scene.min.x, scene.max.x, step) {
            c.push_str(&format!(
                "{} {} m {} {} l S\n",
                num(x(gx)),
                num(margin),
                num(x(gx)),
                num(margin + h)
            ));
        }
        for gy in grid_values(scene.min.y, scene.max.y, step) {
            c.push_str(&format!(
                "{} {} m {} {} l S\n",
                num(margin),
                num(y(gy)),
                num(margin + w),
                num(y(gy))
            ));
        }
    }
    if options.axes {
        c.push_str(&format!("{} RG 0.8 w\n", rgb(colors.axis)));
        if scene.min.y <= 0.0 && scene.max.y >= 0.0 {
            c.push_str(&format!(
                "{} {} m {} {} l S\n",
                num(margin),
                num(y(0.0)),
                num(margin + w),
                num(y(0.0))
            ));
        }
        if scene.min.x <= 0.0 && scene.max.x >= 0.0 {
            c.push_str(&format!(
                "{} {} m {} {} l S\n",
                num(x(0.0)),
                num(margin),
                num(x(0.0)),
                num(margin + h)
            ));
        }
    }
    c.push_str(&format!(
        "{} RG {} rg 1.2 w 1 J 1 j\n",
        rgb(colors.ink),
        rgb(colors.ink)
    ));
    let stroke_state = |c: &mut String, style: &Style| {
        let width = style.width.map_or(1.2, |w| w * 0.6);
        c.push_str(&format!(
            "{} RG {} w ",
            rgb(&blended(style, colors.ink, colors.background)),
            num(width)
        ));
        let pattern = style.dash.pattern();
        if pattern.is_empty() {
            c.push_str("[] 0 d\n");
        } else {
            let list: Vec<String> = pattern.iter().map(|v| num(v * width.max(0.6))).collect();
            c.push_str(&format!("[{}] 0 d\n", list.join(" ")));
        }
    };
    // A PDF keeps each degree of transparency under a name of the page.
    let mut states = String::new();
    for (k, region) in scene.regions.iter().enumerate() {
        states.push_str(&format!("/R{k} << /ca {} >> ", num(region.strength)));
        let ink = region.style.color.as_deref().unwrap_or(colors.ink);
        c.push_str(&format!("q /R{k} gs {} rg\n", rgb(ink)));
        for ring in &region.rings {
            for (i, p) in ring.iter().enumerate() {
                let to = if i == 0 { "m" } else { "l" };
                c.push_str(&format!("{} {} {to}\n", num(x(p.x)), num(y(p.y))));
            }
            c.push_str("h\n");
        }
        c.push_str(if region.whole { "f\nQ\n" } else { "f*\nQ\n" });
    }
    for texture in &scene.textures {
        stroke_state(&mut c, &texture.style);
        for [a, b] in &texture.strokes {
            c.push_str(&format!(
                "{} {} m {} {} l\n",
                num(x(a.x)),
                num(y(a.y)),
                num(x(b.x)),
                num(y(b.y))
            ));
        }
        c.push_str("S\n");
    }
    for polygon in &scene.polygons {
        stroke_state(&mut c, &polygon.style);
        for (i, p) in polygon.corners.iter().enumerate() {
            c.push_str(&format!(
                "{} {} {}\n",
                num(x(p.x)),
                num(y(p.y)),
                if i == 0 { "m" } else { "l" }
            ));
        }
        c.push_str("h S\n");
    }
    for line in &scene.lines {
        stroke_state(&mut c, &line.style);
        let [a, b] = line.ends;
        c.push_str(&format!(
            "{} {} m {} {} l S\n",
            num(x(a.x)),
            num(y(a.y)),
            num(x(b.x)),
            num(y(b.y))
        ));
    }
    for circle in &scene.circles {
        stroke_state(&mut c, &circle.style);
        pdf_circle(
            &mut c,
            x(circle.center.x),
            y(circle.center.y),
            circle.radius * scale,
            "S",
        );
    }
    c.push_str(&format!(
        "[] 0 d {} RG {} rg 1.2 w\n",
        rgb(colors.ink),
        rgb(colors.ink)
    ));
    for path in scene.paths.iter().filter(|p| p.style.opacity != Some(0.0)) {
        stroke_state(&mut c, &path.style);
        for run in &path.runs {
            for (i, p) in run.iter().enumerate() {
                c.push_str(&format!(
                    "{} {} {}\n",
                    num(x(p.x)),
                    num(y(p.y)),
                    if i == 0 { "m" } else { "l" }
                ));
            }
            c.push_str(if path.filled { "h S\n" } else { "S\n" });
        }
    }
    c.push_str(&format!(
        "[] 0 d {} RG {} rg 1.2 w\n",
        rgb(colors.ink),
        rgb(colors.ink)
    ));
    for point in &scene.points {
        let (px, py) = (x(point.position.x), y(point.position.y));
        let tint = rgb(&blended(&point.style, colors.ink, colors.background));
        let radius = point
            .style
            .point_size
            .map_or(if point.derived { 2.4 } else { 2.6 }, |r| r * PDF_SCALE);
        if point.derived {
            c.push_str(&format!("{} rg {} RG\n", rgb(colors.background), tint));
            pdf_circle(&mut c, px, py, radius, "B");
        } else {
            c.push_str(&format!("{tint} rg\n"));
            pdf_circle(&mut c, px, py, radius, "f");
        }
        c.push_str(&format!("{} rg {} RG\n", rgb(colors.ink), rgb(colors.ink)));
        if options.labels && !point.style.name_hidden {
            let [right, down] = point.style.name_offset.unwrap_or_default();
            c.push_str(&format!(
                "BT /F1 10 Tf {} rg {} {} Td {} Tj ET\n",
                rgb(colors.text),
                num(px + 5.0 + right * PDF_SCALE),
                num(py + 5.0 - down * PDF_SCALE),
                match font {
                    Some(font) => {
                        let mut hex = String::from("<");
                        for ch in point.label.chars() {
                            let glyph = font.glyph(ch);
                            used.entry(glyph).or_insert_with(|| font.width(glyph));
                            hex.push_str(&format!("{glyph:04X}"));
                        }
                        hex.push('>');
                        hex
                    }
                    None => format!("({})", pdf_text(&point.label)),
                }
            ));
            c.push_str(&format!("{} rg\n", rgb(colors.ink)));
        }
    }
    for text in scene.texts.iter().filter(|t| options.labels || !t.name) {
        let size = SIZE * text.scale;
        let written = pdf_writable(&text.text, font);
        let (shown, width) = match font {
            Some(font) => {
                let mut hex = String::from("<");
                let mut width = 0.0;
                for ch in written.chars() {
                    let glyph = font.glyph(ch);
                    let advance = *used.entry(glyph).or_insert_with(|| font.width(glyph));
                    width += f64::from(advance) / 1000.0 * size;
                    hex.push_str(&format!("{glyph:04X}"));
                }
                hex.push('>');
                (hex, width)
            }
            // The built-in fonts carry no widths here; an average is enough to centre a short number.
            None => (
                format!("({})", pdf_text(&written)),
                written.chars().count() as f64 * 0.53 * size,
            ),
        };
        let (sin, cos) = text.rotation.sin_cos();
        let back = if text.from_left { 0.0 } else { width / 2.0 };
        let down = size * 0.35;
        let (tx, ty) = (x(text.position.x), y(text.position.y));
        c.push_str(&format!(
            "BT /F1 {} Tf {} rg {} {} {} {} {} {} Tm {shown} Tj ET\n",
            num(size),
            rgb(colors.text),
            num(cos),
            num(sin),
            num(-sin),
            num(cos),
            num(tx - back * cos + down * sin),
            num(ty - back * sin - down * cos),
        ));
    }
    for shape in &scene.shapes {
        let (left, bottom) = (x(shape.corner.x), y(shape.corner.y));
        let at = |[u, v]: [f64; 2]| format!("{} {}", num(left + u * SIZE), num(bottom - v * SIZE));
        c.push_str(&format!(
            "q {} rg\n",
            rgb(shape.color.as_deref().unwrap_or(colors.text))
        ));
        if let Some([u, v, w, h]) = shape.clip {
            c.push_str(&format!(
                "{} {} {} re W n\n",
                at([u, v + h]),
                num(w * SIZE),
                num(h * SIZE)
            ));
        }
        for stroke in &shape.outline {
            c.push_str(&match *stroke {
                Stroke::Move(p) => format!("{} m\n", at(p)),
                Stroke::Line(p) => format!("{} l\n", at(p)),
                Stroke::Curve([a, b, p]) => format!("{} {} {} c\n", at(a), at(b), at(p)),
                Stroke::Close => "h\n".into(),
            });
        }
        c.push_str("f Q\n");
    }
    c.push_str("Q\n");

    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Resources << /Font << /F1 5 0 R >> /ExtGState << {states}>> >> /Contents 4 0 R >>",
            num(w + 2.0 * margin),
            num(h + 2.0 * margin)
        )
        .into_bytes(),
        format!("<< /Length {} >>\nstream\n{}endstream", c.len(), c).into_bytes(),
    ];
    match font {
        None => objects.push(
            format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{} /Encoding /WinAnsiEncoding >>",
                options.face.base_font()
            )
            .into_bytes(),
        ),
        Some(font) => {
            let widths: String = used
                .iter()
                .map(|(glyph, width)| format!("{glyph} [{width}]"))
                .collect::<Vec<_>>()
                .join(" ");
            let [x0, y0, x1, y1] = font.bbox;
            objects.push(b"<< /Type /Font /Subtype /Type0 /BaseFont /EmbeddedLabelFont /Encoding /Identity-H /DescendantFonts [6 0 R] >>".to_vec());
            objects.push(format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /EmbeddedLabelFont /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 7 0 R /CIDToGIDMap /Identity /DW 500 /W [{widths}] >>").into_bytes());
            objects.push(format!("<< /Type /FontDescriptor /FontName /EmbeddedLabelFont /Flags 32 /FontBBox [{x0} {y0} {x1} {y1}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 8 0 R >>", font.ascent, font.descent, font.ascent).into_bytes());
            let mut stream = format!(
                "<< /Length {} /Length1 {} >>\nstream\n",
                font.bytes().len(),
                font.bytes().len()
            )
            .into_bytes();
            stream.extend_from_slice(font.bytes());
            stream.extend_from_slice(b"\nendstream");
            objects.push(stream);
        }
    }
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
    );
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            objects.len() + 1,
            xref
        )
        .as_bytes(),
    );
    pdf
}

/// Appends a circle as four Bézier curves; `paint` is a PDF painting operator (`S`, `f` or `B`).
fn pdf_circle(out: &mut String, cx: f64, cy: f64, r: f64, paint: &str) {
    const K: f64 = 0.552_284_749_8;
    let k = K * r;
    out.push_str(&format!("{} {} m\n", num(cx + r), num(cy)));
    out.push_str(&format!(
        "{} {} {} {} {} {} c\n",
        num(cx + r),
        num(cy + k),
        num(cx + k),
        num(cy + r),
        num(cx),
        num(cy + r)
    ));
    out.push_str(&format!(
        "{} {} {} {} {} {} c\n",
        num(cx - k),
        num(cy + r),
        num(cx - r),
        num(cy + k),
        num(cx - r),
        num(cy)
    ));
    out.push_str(&format!(
        "{} {} {} {} {} {} c\n",
        num(cx - r),
        num(cy - k),
        num(cx - k),
        num(cy - r),
        num(cx),
        num(cy - r)
    ));
    out.push_str(&format!(
        "{} {} {} {} {} {} c\n{paint}\n",
        num(cx + k),
        num(cy - r),
        num(cx + r),
        num(cy - k),
        num(cx + r),
        num(cy)
    ));
}

/// IDs of every object an export draws are validated by `Construction::validate`; this helper
/// exists so callers can report how many objects an export contains.
pub fn drawable_count(scene: &Scene) -> usize {
    scene.points.len() + scene.lines.len() + scene.circles.len() + scene.polygons.len()
}

#[allow(dead_code)]
fn _assert_object_id_used(_: ObjectId) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Construction {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let top = c.add_point(Vec2::new(2.0, 3.0)).unwrap();
        c.add_polygon(&[a, b, top]).unwrap();
        c.add_circle_three(a, b, top).unwrap();
        c.add_line(a, top).unwrap();
        c.set_label(a, Some("A<&>".into())).unwrap();
        c
    }

    #[test]
    fn svg_escapes_labels_and_contains_every_kind() {
        let svg = to_svg(&sample(), &ExportOptions::default()).unwrap();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("A&lt;&amp;&gt;"));
        assert!(!svg.contains("A<&>"));
        assert!(svg.contains("<polygon") && svg.contains("<line") && svg.contains("<circle"));
    }

    #[test]
    fn a_conic_is_exported_however_it_was_made() {
        let mut c = Construction::new();
        let places = [(3.0, 0.0), (0.0, 2.0), (-3.0, 0.0), (0.0, -2.0), (1.8, 1.6)];
        let points = places.map(|(x, y)| c.add_point(Vec2::new(x, y)).unwrap());
        // Both are x² / 9 + y² / 4 = 1.
        c.add_conic_through(&points).unwrap();
        c.add_conic_equation([4.0, 0.0, 9.0, 0.0, 0.0, -36.0])
            .unwrap();
        let paths = build_scene(&c).unwrap().paths;
        assert_eq!(paths.len(), 2);
        for p in paths.iter().flat_map(|path| path.runs.iter().flatten()) {
            assert!(
                (p.x * p.x / 9.0 + p.y * p.y / 4.0 - 1.0).abs() < 1e-6,
                "{p:?}"
            );
        }
    }

    #[test]
    fn a_name_is_written_where_it_was_put_or_not_at_all() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::ZERO).unwrap();
        c.set_label(a, Some("Name".into())).unwrap();
        let options = ExportOptions::default();
        let place = |c: &Construction| -> Vec<f64> {
            let svg = to_svg(c, &options).unwrap();
            let tag = svg.split("<text ").find(|t| t.contains("Name")).unwrap();
            (tag.split('"').skip(1).step_by(2).take(2))
                .map(|v| v.parse().unwrap())
                .collect()
        };
        let before = place(&c);
        let mut style = Style {
            name_offset: Some([-30.0, 12.0]),
            ..Style::default()
        };
        c.set_style(a, Some(style.clone())).unwrap();
        let after = place(&c);
        assert!((after[0] - before[0] + 30.0).abs() < 0.01);
        assert!((after[1] - before[1] - 12.0).abs() < 0.01);
        assert!(to_tikz(&c, &options)
            .unwrap()
            .contains("xshift=-18pt, yshift=-7.2pt"));
        style.name_hidden = true;
        c.set_style(a, Some(style.clone())).unwrap();
        assert!(!to_svg(&c, &options).unwrap().contains("Name"));
        assert!(!to_tikz(&c, &options).unwrap().contains("Name"));
        // It is kept in the file, and a name far from its point is refused.
        let read = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(read.get(a).unwrap().style, Some(style.clone()));
        style.name_offset = Some([0.0, 1e6]);
        assert!(c.set_style(a, Some(style)).is_err());
    }

    #[test]
    fn tikz_escapes_latex_and_closes_the_picture() {
        let mut c = sample();
        c.set_label(ObjectId(1), Some("A_1 & $x$".into())).unwrap();
        let tikz = to_tikz(&c, &ExportOptions::default()).unwrap();
        assert!(tikz.contains("A\\_1 \\& \\$x\\$"));
        assert!(tikz.trim_end().ends_with("\\end{tikzpicture}"));
        assert!(tikz.contains("circle (") && tikz.contains("-- cycle"));
    }

    #[test]
    fn pdf_has_consistent_cross_reference_offsets() {
        let pdf = to_pdf(&sample(), &ExportOptions::default()).unwrap();
        let text = String::from_utf8(pdf.clone()).unwrap();
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.trim_end().ends_with("%%EOF"));
        let start: usize = text
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(&text[start..start + 4], "xref");
        // Every listed offset must point at the matching "N 0 obj".
        let table: Vec<&str> = text[start..].lines().skip(3).take(5).collect();
        for (i, entry) in table.iter().enumerate() {
            let offset: usize = entry[..10].parse().unwrap();
            assert!(text[offset..].starts_with(&format!("{} 0 obj", i + 1)));
        }
    }

    #[test]
    fn styles_reach_every_format() {
        let mut c = sample();
        let line = c
            .objects
            .iter()
            .find(|o| matches!(o.kind, ObjectKind::Line { .. }))
            .unwrap()
            .id;
        c.set_style(
            line,
            Some(Style {
                color: Some("#ff8800".into()),
                width: Some(4.0),
                dash: crate::Dash::Dashed,
                opacity: Some(0.5),
                point_size: None,
                ..Style::default()
            }),
        )
        .unwrap();
        let svg = to_svg(&c, &ExportOptions::default()).unwrap();
        assert!(
            svg.contains("stroke=\"#ff8800\"")
                && svg.contains("stroke-dasharray=\"20 14\"")
                && svg.contains("stroke-opacity=\"0.5\"")
        );
        let tikz = to_tikz(&c, &ExportOptions::default()).unwrap();
        assert!(
            tikz.contains("dash pattern=on 8pt off 5.6pt")
                && tikz.contains("rgb,255:red,255;green,136;blue,0")
        );
        let pdf = String::from_utf8(to_pdf(&c, &ExportOptions::default()).unwrap()).unwrap();
        assert!(pdf.contains("] 0 d") && pdf.contains("[12 8.4] 0 d"));
        assert!(c
            .set_style(
                line,
                Some(Style {
                    color: Some("red".into()),
                    ..Style::default()
                })
            )
            .is_err());
        assert!(c
            .set_style(
                line,
                Some(Style {
                    width: Some(99.0),
                    ..Style::default()
                })
            )
            .is_err());
    }

    #[test]
    fn universe_theme_changes_colours_only() {
        let print = to_svg(&sample(), &ExportOptions::default()).unwrap();
        let dark = to_svg(
            &sample(),
            &ExportOptions {
                theme: Theme::Universe,
                ..ExportOptions::default()
            },
        )
        .unwrap();
        assert!(print.contains("#ffffff") && dark.contains("#000000"));
    }

    #[test]
    fn manim_theme_gives_each_kind_its_manim_colour() {
        let mut c = sample();
        let a = c.add_point(Vec2::new(-1.0, -1.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.5)).unwrap();
        let s = c.add_segment(a, b).unwrap();
        c.set_style(
            s,
            Some(Style {
                color: Some("#123456".into()),
                ..Style::default()
            }),
        )
        .unwrap();
        c.add_circle(a, b).unwrap();
        let manim = ExportOptions {
            theme: Theme::Manim,
            ..ExportOptions::default()
        };
        let svg = to_svg(&c, &manim).unwrap();
        // A circle turns brick red on white paper; a colour of its own is kept.
        assert!(svg.contains("#b03c22") && svg.contains("#ffffff") && !svg.contains("#000000"));
        assert!(svg.contains("#123456"));
        assert!(!to_tikz(&c, &manim).unwrap().contains("fill[black]"));
        assert!(!to_svg(&c, &ExportOptions::default())
            .unwrap()
            .contains("#b03c22"));
    }

    #[test]
    fn empty_construction_still_exports() {
        let empty = Construction::new();
        assert!(to_svg(&empty, &ExportOptions::default()).is_ok());
        assert!(to_pdf(&empty, &ExportOptions::default()).is_ok());
        assert!(to_tikz(&empty, &ExportOptions::default()).is_ok());
    }

    #[test]
    fn grid_step_is_one_two_or_five_times_a_power_of_ten() {
        assert_eq!(grid_step(10.0), 1.0);
        assert_eq!(grid_step(20.0), 2.0);
        assert_eq!(grid_step(50.0), 5.0);
        assert_eq!(grid_step(0.5), 0.05);
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;

    #[test]
    fn formulas_are_drawn_as_the_page_typesets_them_and_else_read_plainly() {
        let mut c = Construction::new();
        c.add_point(Vec2::new(-4.0, -3.0)).unwrap();
        let far = c.add_point(Vec2::new(4.0, 3.0)).unwrap();
        c.set_label(far, Some("Q".into())).unwrap();
        let id = c
            .add_text("so $a^2 = \\val{x(Q)^2}$\n$\\frac{a}{b}$", Vec2::ZERO, None)
            .unwrap();
        let mut options = ExportOptions::default();
        let svg = to_svg(&c, &options).unwrap();
        assert!(svg.contains(">so a² = 16</text>") && svg.contains(">a/b</text>"));
        assert!(!svg.contains('$') && !svg.contains('\\'));
        let tikz = to_tikz(&c, &options).unwrap();
        assert!(tikz.contains("{so $a^2 = {16}$}") && tikz.contains(r"{$\frac{a}{b}$}"));
        // As the page has typeset it.
        let words = |text: &str, x: f64| crate::typeset::Words {
            text: text.into(),
            x,
            y: -0.5,
            serif: None,
        };
        options.typeset = vec![crate::typeset::Typeset {
            id,
            words: vec![words("so", 0.4)],
            shapes: vec![crate::typeset::Shape {
                d: "M0 0H100V-100z".into(),
                matrix: [0.01, 0.0, 0.0, 0.01, 2.0, -0.5],
                clip: Some([2.0, -1.0, 0.5, 0.5]),
                color: Some("#ff0000".into()),
            }],
        }];
        let svg = to_svg(&c, &options).unwrap();
        assert!(svg.contains(">so</text>") && !svg.contains("a²") && !svg.contains("a/b"));
        assert!(svg.contains("clip-path=\"url(#formula0)\"") && svg.contains("fill=\"#ff0000\""));
        // A triangle one letter high and wide.
        let path = svg.split("<path d=\"").last().unwrap();
        let numbers: Vec<f64> = path
            .split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .filter_map(|n| n.parse().ok())
            .take(6)
            .collect();
        let near = |a: f64, b: f64| (a - b).abs() < 0.01;
        assert!(near(numbers[2] - numbers[0], 15.0) && near(numbers[3], numbers[1]));
        assert!(near(numbers[5] - numbers[1], -15.0) && near(numbers[4], numbers[2]));
        let pdf = String::from_utf8_lossy(&to_pdf(&c, &options).unwrap()).into_owned();
        assert!(pdf.contains(" re W n\n") && pdf.contains("h\nf Q\n") && pdf.contains("(so) Tj"));
    }

    #[test]
    fn arcs_sectors_and_functions_reach_every_format() {
        let mut c = Construction::new();
        let o = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let s = c.add_point(Vec2::new(2.0, 0.0)).unwrap();
        let e = c.add_point(Vec2::new(0.0, 2.0)).unwrap();
        c.add_arc(o, s, e).unwrap();
        c.add_sector(o, e, s).unwrap();
        c.add_function("1/x").unwrap();
        let scene = build_scene(&c).unwrap();
        assert_eq!(scene.paths.len(), 3);
        assert!(scene.paths[2].runs.len() >= 2, "1/x is cut at its pole");
        let options = ExportOptions::default();
        assert!(to_svg(&c, &options).unwrap().contains("<polyline"));
        assert!(to_svg(&c, &options).unwrap().contains("<polygon"));
        assert!(to_tikz(&c, &options).unwrap().contains("-- cycle"));
        assert!(to_pdf(&c, &options).unwrap().len() > 500);
    }
}

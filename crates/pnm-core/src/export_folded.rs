//! The picture of a sheet of paper as it lies folded, seen from above, for the exports.
//!
//! The faces are opaque and drawn from the lowest to the highest, so that each covers those under it. The frame holds the open
//! sheet too, and all the way of a fold along one crease: pictures of it at different angles have the same size and lie over
//! each other.

use crate::export::{Scene, ScenePath, ScenePoint, SceneRegion, Theme};
use crate::export_marks::{add_texts, with_texts};
use crate::fold::{FoldedView, Folding};
use crate::geometry::PaperColours;
use crate::layers::hidden;
use crate::repeat::uncovered;
use crate::simulate::bounds;
use crate::{Construction, GeometryError, ObjectId, ObjectKind, Style, Vec2, PARAMETER_TOLERANCE};

/// The sheet as it is folded now.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldedPaper {
    pub view: FoldedView,
    /// The fold it is in, when that is along one crease.
    pub folding: Option<Folding>,
    /// The faces have the two colours in which no two along a crease are alike, and not those of front and back.
    pub two: bool,
    /// Whether what lies under one layer of paper is seen, faintly.
    pub through: bool,
}

/// How strong the inside of a polygon is, how much is left of it on the back of the paper, and of a line under a layer.
const FILL: f64 = 0.08;
const BEHIND: f64 = 0.25;
const UNDER: f64 = 0.22;
/// The edges of the faces: how strong and how wide they are.
const EDGE: (f64, f64) = (0.4, 1.0);

/// The front and the back of the sheet as `[r, g, b]`: the paper of the page on black, a pale one on white.
fn tones(colours: PaperColours, theme: Theme) -> [[f64; 3]; 2] {
    let dark = theme == Theme::Universe;
    let of = |on_black: [[u8; 3]; 2], on_white: [[u8; 3]; 2]| {
        (if dark { on_black } else { on_white }).map(|tone| tone.map(f64::from))
    };
    match colours {
        PaperColours::Blue => of(
            [[17, 31, 58], [46, 62, 98]],
            [[225, 234, 246], [246, 249, 252]],
        ),
        PaperColours::Red => of(
            [[56, 22, 28], [98, 58, 60]],
            [[246, 229, 229], [252, 246, 246]],
        ),
        PaperColours::Green => of(
            [[14, 44, 40], [44, 84, 76]],
            [[225, 240, 235], [245, 250, 248]],
        ),
        PaperColours::Gold => of(
            [[50, 38, 14], [92, 76, 46]],
            [[245, 236, 214], [251, 248, 240]],
        ),
        PaperColours::Violet => of(
            [[38, 24, 62], [72, 56, 104]],
            [[234, 228, 243], [249, 246, 252]],
        ),
        PaperColours::White => of(
            [[96, 102, 114], [70, 75, 86]],
            [[239, 240, 242], [251, 252, 252]],
        ),
    }
}

/// `#rrggbb` of a tone that is `shade` lighter or darker, as the page shades a face that is tilted.
fn shaded(tone: [f64; 3], shade: f64) -> String {
    let [r, g, b] = tone.map(|v| (v * (1.0 + 0.45 * shade)).round().clamp(0.0, 255.0) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The runs of a list `[x0, y0, ...]` with NaN between them.
fn runs(list: &[f64]) -> Vec<Vec<Vec2>> {
    let points: Vec<Vec2> = list.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect();
    (points.split(|p| !p.is_valid()).filter(|run| run.len() > 1))
        .map(<[Vec2]>::to_vec)
        .collect()
}

/// What an export draws of folded paper. Measurements, angles, marks and the names of lines are left out, as on the page:
/// they are those of the open sheet.
pub(crate) fn scene(
    construction: &Construction,
    paper: &FoldedPaper,
    theme: Theme,
) -> Result<Scene, GeometryError> {
    construction.validate()?;
    let FoldedPaper {
        view,
        folding,
        two,
        through,
    } = paper;
    let sheet = construction.paper_sheet().ok_or_else(|| {
        GeometryError::InvalidProject("only a sheet of paper can be folded".into())
    })?;
    let slack = PARAMETER_TOLERANCE * sheet.reach();
    let object = |id: ObjectId| construction.get(id).filter(|o| !o.hidden);

    // On its way the paper is between where it was and where it comes to lie.
    let over = folding.map(|f| construction.folded_view(Some(&f.whole())));
    let faces = view.faces.iter().chain(over.iter().flat_map(|v| &v.faces));
    let rings = faces.flat_map(|face| &face.ring).copied();
    let points = (construction.objects().iter().filter(|o| !o.hidden))
        .filter_map(|o| construction.point_position(o.id));
    let [x0, y0, x1, y1] = bounds(sheet.outline.iter().copied().chain(rings).chain(points));
    // The margin of every picture of the plane.
    let pad = Vec2::new(((x1 - x0) * 0.1).max(1.0), ((y1 - y0) * 0.1).max(1.0));
    let (min, max) = with_texts(
        construction,
        Vec2::new(x0, y0) - pad,
        Vec2::new(x1, y1) + pad,
    );
    let mut out = Scene {
        min,
        max,
        regions: Vec::new(),
        textures: Vec::new(),
        points: Vec::new(),
        lines: Vec::new(),
        circles: Vec::new(),
        polygons: Vec::new(),
        paths: Vec::new(),
        texts: Vec::new(),
        shapes: Vec::new(),
    };

    let colours =
        (construction.geometry.paper.as_ref()).map_or_else(Default::default, |p| p.colours);
    let ink = tones(colours, theme);
    for (i, face) in view.faces.iter().enumerate() {
        let second = if *two { face.other } else { face.back };
        out.regions.push(SceneRegion {
            rings: vec![face.ring.clone()],
            whole: true,
            strength: 1.0,
            style: Style {
                color: Some(shaded(ink[usize::from(second)], face.shade)),
                ..Style::default()
            },
        });
        for (_, (id, behind, ring)) in view.fills.iter().filter(|(on, _)| *on == i) {
            let Some(object) = object(*id) else { continue };
            out.regions.push(SceneRegion {
                rings: vec![ring.clone()],
                whole: true,
                strength: FILL * if *behind { BEHIND } else { 1.0 },
                style: object.style.clone().unwrap_or_default(),
            });
        }
    }

    // The edges of the faces where no paper is over them, each once.
    let stack: Vec<(&Vec<Vec2>, [f64; 4])> = (view.faces.iter())
        .map(|face| (&face.ring, bounds(face.ring.iter().copied())))
        .collect();
    let mut edges: Vec<[Vec2; 2]> = Vec::new();
    for (i, (ring, _)) in stack.iter().enumerate().rev() {
        for (k, a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            if a.distance(b) <= slack {
                continue;
            }
            let at = |t: f64| *a + (b - *a) * t;
            for (from, to, _) in (hidden([*a, b], &stack[i + 1..], slack).into_iter())
                .filter(|(.., layers)| *layers == 0)
            {
                let open = uncovered([at(from), at(to)], edges.iter().copied(), slack);
                edges.extend(open);
            }
        }
    }
    out.paths.push(ScenePath {
        runs: edges.into_iter().map(Vec::from).collect(),
        filled: false,
        style: Style {
            opacity: Some(EDGE.0),
            width: Some(EDGE.1),
            ..Style::default()
        },
    });

    let faint = |style: Style| Style {
        opacity: Some(style.opacity.unwrap_or(1.0) * UNDER),
        width: Some(style.width.unwrap_or(1.7).min(1.7)),
        ..style
    };
    let plain = view.strokes.iter().map(|seen| (None, seen));
    let folded = view.creases.iter().map(|(way, seen)| (Some(way), seen));
    // What is under paper first, for what is over it to cross it.
    let (under, over): (Vec<_>, Vec<_>) =
        plain.chain(folded).partition(|(_, (_, under, _))| *under);
    for (way, (id, under, run)) in under.into_iter().filter(|_| *through).chain(over) {
        let Some(object) = object(*id) else { continue };
        let own = object.style.as_ref();
        let style = way.map_or_else(|| own.cloned().unwrap_or_default(), |way| way.style(own));
        out.paths.push(ScenePath {
            runs: runs(run),
            filled: false,
            style: if *under { faint(style) } else { style },
        });
    }

    for (id, _, position) in view.points.iter().filter(|(_, under, _)| !under) {
        let Some(object) = object(*id) else { continue };
        out.points.push(ScenePoint {
            label: (object.label.clone()).unwrap_or_else(|| format!("P{}", id.0)),
            position: *position,
            derived: !matches!(object.kind, ObjectKind::Point { .. }),
            style: object.style.clone().unwrap_or_default(),
        });
    }
    add_texts(construction, &mut out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{to_pdf, to_svg, to_tikz, ExportOptions};
    use crate::origami::Crease;
    use crate::pattern::FoldWay;

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// The square with a point and a segment that the right part covers when it goes over the crease `x = 1`, a point beside
    /// it, and a polygon on the part that turns.
    fn halved() -> (Construction, [ObjectId; 3], FoldedPaper) {
        let mut c = Construction::new_origami();
        let covered = c.add_point(at(0.0, 0.0)).unwrap();
        let beside = c.add_point(at(-3.0, 0.0)).unwrap();
        let line = c.add_segment(beside, covered).unwrap();
        let corners = [at(2.0, 1.0), at(3.0, 1.0), at(3.0, 2.0)].map(|p| c.add_point(p).unwrap());
        c.add_polygon(&corners).unwrap();
        let crease = Crease::between(at(3.0, 0.0), at(-1.0, 0.0)).unwrap();
        let sheet = c.paper_sheet().unwrap();
        let folding = Folding::new(&sheet, crease, Some(at(3.0, 0.0)), 1.0);
        let view = c.folded_view(Some(&folding));
        let paper = FoldedPaper {
            view,
            folding: Some(folding),
            two: false,
            through: true,
        };
        (c, [covered, beside, line], paper)
    }

    #[test]
    fn folded_paper_is_drawn_as_it_lies() {
        let (mut c, [_, beside, line], mut paper) = halved();
        let out = scene(&c, &paper, Theme::Print).unwrap();
        // The front, then its other part with the back up, which has the polygon.
        let tone = |i: usize| out.regions[i].style.color.clone().unwrap();
        assert_eq!((tone(0), tone(1)), ("#e1eaf6".into(), "#f6f9fc".into()));
        let strengths: Vec<f64> = out.regions.iter().map(|r| r.strength).collect();
        assert_eq!(strengths, [1.0, 1.0, FILL * BEHIND]);
        // The frame is that of the open sheet, from -4 to 4.
        assert!((out.min.x + 5.0).abs() < 1e-9 && (out.max.x - 5.0).abs() < 1e-9);
        // The point under paper is not drawn, and the segment up to the paper over it: that ends at -2.
        assert!(out.points.iter().any(|p| p.position == at(-3.0, 0.0)));
        assert!(!out.points.iter().any(|p| p.position == at(0.0, 0.0)));
        let ends = |faint: bool| -> Vec<Vec2> {
            let own = out.paths.iter().skip(1);
            let own = own.filter(|p| p.style.opacity.is_some() == faint);
            let level = |run: &&Vec<Vec2>| run.iter().all(|p| p.y == 0.0);
            own.flat_map(|p| &p.runs)
                .filter(level)
                .flatten()
                .copied()
                .collect()
        };
        assert_eq!(ends(false), [at(-3.0, 0.0), at(-2.0, 0.0)]);
        assert_eq!(ends(true), [at(-2.0, 0.0), at(0.0, 0.0)]);
        // The edges of the faces are drawn once, and not where paper is over them: the upper sides go from -4 to -2 and on.
        let edges = &out.paths[0].runs;
        let long: f64 = edges.iter().map(|e| e[0].distance(e[1])).sum();
        assert!(
            (long - (8.0 + 2.0 + 2.0 + 2.0 * 8.0 + 2.0 * 3.0)).abs() < 1e-9,
            "{long}"
        );

        paper.through = false;
        let alone = scene(&c, &paper, Theme::Print).unwrap();
        assert!(alone
            .paths
            .iter()
            .skip(1)
            .all(|p| p.style.opacity.is_none()));
        assert_eq!(
            alone.paths.len(),
            out.paths
                .iter()
                .filter(|p| p.style.opacity.is_none())
                .count()
                + 1
        );
        for id in [beside, line] {
            c.set_hidden(id, true).unwrap();
        }
        let fewer = scene(&c, &paper, Theme::Print).unwrap();
        assert_eq!(fewer.points.len() + 1, alone.points.len());
        assert!(fewer.paths.len() < alone.paths.len());
    }

    #[test]
    fn the_frame_is_the_same_all_the_way_of_a_fold() {
        let (c, _, _) = halved();
        let sheet = c.paper_sheet().unwrap();
        // Aslant, so that the paper comes to lie beside the sheet as well.
        let crease = Crease::through(at(-4.0, -3.0), at(4.0, 1.0)).unwrap();
        let frames = [0.2, 0.6, 1.0].map(|share| {
            let folding = Folding::new(&sheet, crease, Some(at(4.0, -4.0)), share);
            let paper = FoldedPaper {
                view: c.folded_view(Some(&folding)),
                folding: Some(folding),
                two: false,
                through: false,
            };
            let out = scene(&c, &paper, Theme::Print).unwrap();
            [out.min, out.max]
        });
        assert!(frames[0][0].x < -5.0, "{frames:?}");
        assert_eq!((frames[0], frames[1]), (frames[2], frames[2]));
    }

    #[test]
    fn every_format_has_the_folded_paper_and_the_open_sheet_without_it() {
        let (mut c, _, _) = halved();
        let ends = [at(1.0, -3.0), at(1.0, 3.0)].map(|p| c.add_point(p).unwrap());
        let crease = c.add_line(ends[0], ends[1]).unwrap();
        c.fold_line(crease, Some(FoldWay::Valley)).unwrap();
        let laid = c.folded_all(&mut None, 0.5, false).unwrap();
        let open = ExportOptions::default();
        for theme in [Theme::Print, Theme::Universe, Theme::Manim] {
            let options = ExportOptions {
                theme,
                folded: Some(FoldedPaper {
                    view: c.laid_view_without(&laid, &[crease]),
                    folding: None,
                    two: true,
                    through: false,
                }),
                ..open.clone()
            };
            let svg = to_svg(&c, &options).unwrap();
            assert_eq!(svg.matches("fill-opacity=\"1\"").count(), 2, "{theme:?}");
            let tikz = to_tikz(&c, &options).unwrap();
            assert_eq!(tikz.matches("fill opacity=1,").count(), 2, "{theme:?}");
            let pdf = to_pdf(&c, &options).unwrap();
            assert!(
                String::from_utf8_lossy(&pdf).contains("/ca 1 "),
                "{theme:?}"
            );
        }
        assert!(!to_svg(&c, &open).unwrap().contains("fill-opacity=\"1\""));
    }
}

//! Draws the small pictures of the map of geometries: in each of them the same triangle in its circle, built by the engine.
//!
//! `cargo run -p pnm-core --example map_pictures > apps/web/src/lib/mapPictures.json`
//!
//! A picture is `{ "kinds": "gct…", "frames": [[[x, y, …], …], …] }`: the strokes of every frame in the same order and with the
//! same number of points, so that one frame can be moved into the next. A stroke is part of the ground (`g`), the circle (`c`),
//! the triangle (`t`) or a dot (`d`, its place alone). The window goes from -100 to 100 each way, y upwards.

use pnm_core::export::{build_scene, Scene};
use pnm_core::geometry::{
    DomainConfig, DomainKind, GaugeConfig, GeometryFamily, PolyhedronConfig, PolyhedronKind,
    SurfaceConfig, SurfaceKind,
};
use pnm_core::planes::{moulton::Moulton, PlaneConfig};
use pnm_core::style::Style;
use pnm_core::{Construction, GeometryError, History, ObjectId, Vec2};
use std::f64::consts::TAU;

const FRAMES: usize = 8;
const CIRCLE: &str = "#000001";
const TRIANGLE: &str = "#000002";

/// Where the figure stands in a geometry, and what of it is shown.
struct Plate {
    id: &'static str,
    make: fn() -> Construction,
    /// The middle of the circle, its radius as drawn and the angle the triangle begins at.
    middle: Vec2,
    radius: f64,
    start: f64,
    /// The middle of the window and half its side.
    window: (Vec2, f64),
    build: fn(&mut Construction, &Plate, f64) -> Result<(), GeometryError>,
}

fn tag(c: &mut Construction, id: ObjectId, color: &str) -> Result<(), GeometryError> {
    let style = Style {
        color: Some(color.into()),
        ..Style::default()
    };
    c.set_style(id, Some(style))
}

fn way(angle: f64) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

/// A circle about the middle and a triangle with its corners on it, `turn` of a third of the way round.
fn inscribed(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let middle = c.add_point(plate.middle)?;
    let rim = c.add_point(plate.middle + way(0.3) * plate.radius)?;
    let circle = c.add_circle(middle, rim)?;
    tag(c, circle, CIRCLE)?;
    let corners = (0..3)
        .map(|i| {
            let angle = plate.start + (turn + f64::from(i)) * TAU / 3.0;
            c.add_point_on(circle, plate.middle + way(angle) * plate.radius)
        })
        .collect::<Result<Vec<_>, _>>()?;
    sides(c, &corners)
}

fn sides(c: &mut Construction, corners: &[ObjectId]) -> Result<(), GeometryError> {
    for i in 0..3 {
        let side = c.add_segment(corners[i], corners[(i + 1) % 3])?;
        tag(c, side, TRIANGLE)?;
    }
    Ok(())
}

/// Where circles are not measured: the conic through five points, the corners of the triangle on it.
fn in_conic(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let at = |angle: f64| {
        let w = way(angle);
        plate.middle + Vec2::new(w.x + 0.35 * w.y, 0.8 * w.y) * plate.radius
    };
    let five = (0..5)
        .map(|i| c.add_point(at(f64::from(i) * TAU / 5.0)))
        .collect::<Result<Vec<_>, _>>()?;
    let conic = c.add_conic_through(&five)?;
    tag(c, conic, CIRCLE)?;
    let corners = (0..3)
        .map(|i| c.add_point(at(plate.start + (turn + f64::from(i)) * TAU / 3.0)))
        .collect::<Result<Vec<_>, _>>()?;
    for i in 0..3 {
        let side = c.add_line(corners[i], corners[(i + 1) % 3])?;
        tag(c, side, TRIANGLE)?;
    }
    Ok(())
}

/// Where there is no circle at all: the triangle alone.
fn alone(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let corners = (0..3)
        .map(|i| {
            let angle = plate.start + (turn + f64::from(i)) * TAU / 3.0;
            c.add_point(plate.middle + way(angle) * plate.radius)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for i in 0..3 {
        let side = c.add_line(corners[i], corners[(i + 1) % 3])?;
        tag(c, side, TRIANGLE)?;
    }
    Ok(())
}

fn surface(kind: SurfaceKind, size: f64) -> Construction {
    let mut c = Construction::new();
    let config = SurfaceConfig {
        kind,
        size,
        outline: Default::default(),
    };
    History::default()
        .enter_surface(&mut c, Some(config), false, true)
        .unwrap();
    c
}

fn polyhedron() -> Construction {
    let mut c = Construction::new();
    let config = PolyhedronConfig::of(PolyhedronKind::Octahedron);
    History::default()
        .enter_polyhedron(&mut c, config, true)
        .unwrap();
    c
}

fn holes(strings: bool) -> Construction {
    let mut c = Construction::new_riemannian();
    if strings {
        c = Construction::new();
        History::default()
            .enter_surface(&mut c, None, true, true)
            .unwrap();
    }
    let at = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
    c.add_hole(at, if strings { 0.25 } else { 0.35 }).unwrap();
    c
}

fn plates() -> Vec<Plate> {
    let zero = Vec2::ZERO;
    let plate = |id, make, middle, radius, start, window| Plate {
        id,
        make,
        middle,
        radius,
        start,
        window,
        build: inscribed,
    };
    let ck = |id, make| plate(id, make, zero, 1.0, 1.2, (zero, 2.2));
    vec![
        plate(
            "euclidean",
            Construction::new,
            zero,
            1.0,
            1.57,
            (zero, 1.25),
        ),
        plate(
            "hyperbolic",
            Construction::new_hyperbolic,
            zero,
            0.72,
            1.57,
            (zero, 1.06),
        ),
        plate(
            "spherical",
            Construction::new_spherical,
            zero,
            0.72,
            1.57,
            (zero, 1.25),
        ),
        ck("co_minkowski", || {
            Construction::new_cayley_klein(-1.0, 0.0).unwrap()
        }),
        ck("galilean", || {
            Construction::new_cayley_klein(0.0, 0.0).unwrap()
        }),
        ck("co_euclidean", || {
            Construction::new_cayley_klein(1.0, 0.0).unwrap()
        }),
        ck("de_sitter", || {
            Construction::new_cayley_klein(-1.0, -1.0).unwrap()
        }),
        ck("minkowski", Construction::new_minkowski),
        ck("anti_de_sitter", || {
            Construction::new_cayley_klein(1.0, -1.0).unwrap()
        }),
        plate(
            "lp",
            || Construction::new_normed(GaugeConfig::lp(1.0)).unwrap(),
            zero,
            1.0,
            1.57,
            (zero, 1.25),
        ),
        plate(
            "hexagonal",
            || {
                Construction::new_normed(GaugeConfig {
                    kind: pnm_core::geometry::GaugeKind::Hexagon,
                    ..GaugeConfig::lp(0.0)
                })
                .unwrap()
            },
            zero,
            1.0,
            1.57,
            (zero, 1.25),
        ),
        plate(
            "hilbert",
            || Construction::new_hilbert(DomainConfig::of(DomainKind::Triangle)).unwrap(),
            zero,
            0.34,
            1.57,
            (Vec2::new(0.0, 0.22), 1.0),
        ),
        plate(
            "holes",
            || holes(false),
            Vec2::new(0.9, 0.5),
            1.9,
            0.6,
            (Vec2::new(0.3, 0.2), 3.6),
        ),
        plate(
            "strings",
            || holes(true),
            Vec2::new(0.7, 0.2),
            1.6,
            0.6,
            (Vec2::new(0.3, 0.0), 2.6),
        ),
        plate(
            "wormhole",
            || surface(SurfaceKind::Wormhole, 1.0),
            Vec2::new(1.6, 0.6),
            1.5,
            0.6,
            (Vec2::new(0.6, 0.2), 3.0),
        ),
        plate(
            "wheel",
            || surface(SurfaceKind::Wheel, 1.0),
            Vec2::new(0.8, 0.5),
            1.5,
            0.6,
            (zero, 3.0),
        ),
        plate(
            "polyhedral",
            polyhedron,
            Vec2::new(0.4, 0.5),
            1.0,
            0.6,
            (zero, 3.0),
        ),
        plate(
            "torus",
            || Construction::new_glued(GeometryFamily::Torus).unwrap(),
            Vec2::new(4.2, 2.6),
            2.4,
            0.5,
            (zero, 6.6),
        ),
        plate(
            "mobius",
            || Construction::new_glued(GeometryFamily::Mobius).unwrap(),
            Vec2::new(4.6, 0.6),
            1.9,
            0.5,
            (zero, 6.6),
        ),
        plate(
            "klein_bottle",
            || Construction::new_glued(GeometryFamily::KleinBottle).unwrap(),
            Vec2::new(4.4, 2.0),
            2.2,
            0.5,
            (zero, 6.6),
        ),
        plate(
            "inversive",
            Construction::new_inversive,
            zero,
            1.0,
            1.57,
            (zero, 1.25),
        ),
        Plate {
            build: in_conic,
            ..plate(
                "projective",
                Construction::new_projective,
                zero,
                0.8,
                1.57,
                (zero, 1.4),
            )
        },
        Plate {
            build: in_conic,
            ..plate("affine", Construction::new, zero, 0.9, 1.57, (zero, 1.25))
        },
        Plate {
            build: alone,
            ..plate(
                "moulton",
                || Construction::new_plane(PlaneConfig::Moulton(Moulton { bend: 2.5 })),
                Vec2::new(0.1, 0.1),
                1.0,
                1.3,
                (zero, 1.7),
            )
        },
    ]
}

type Stroke = (char, Vec<Vec2>);

/// The part of the piece from `a` to `b` inside the window.
fn clipped(a: Vec2, b: Vec2, (middle, half): (Vec2, f64)) -> Option<(Vec2, Vec2)> {
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    let d = b - a;
    for (start, along) in [(a.x - middle.x, d.x), (a.y - middle.y, d.y)] {
        if along == 0.0 {
            if start.abs() > half {
                return None;
            }
            continue;
        }
        let (one, other) = ((-half - start) / along, (half - start) / along);
        from = from.max(one.min(other));
        to = to.min(one.max(other));
    }
    (from < to).then(|| (a + d * from, a + d * to))
}

/// What a scene draws, cut to the window: the pieces that hang together are one stroke.
fn strokes(scene: &Scene, window: (Vec2, f64)) -> Vec<Stroke> {
    let kind = |style: &Style| match style.color.as_deref() {
        Some(CIRCLE) => 'c',
        Some(TRIANGLE) => 't',
        _ => 'g',
    };
    let mut runs: Vec<Stroke> = Vec::new();
    for path in &scene.paths {
        for run in &path.runs {
            runs.push((kind(&path.style), run.clone()));
        }
    }
    for line in &scene.lines {
        runs.push((kind(&line.style), line.ends.to_vec()));
    }
    for circle in &scene.circles {
        let round =
            (0..=96).map(|i| circle.center + way(f64::from(i) * TAU / 96.0) * circle.radius);
        runs.push((kind(&circle.style), round.collect()));
    }
    for polygon in &scene.polygons {
        let mut ring = polygon.corners.clone();
        ring.push(ring[0]);
        runs.push((kind(&polygon.style), ring));
    }
    let mut out: Vec<Stroke> = Vec::new();
    for (kind, run) in runs {
        let mut piece: Vec<Vec2> = Vec::new();
        for pair in run.windows(2) {
            let Some((a, b)) = clipped(pair[0], pair[1], window) else {
                continue;
            };
            if piece.last().is_none_or(|p| p.distance(a) > 1e-6 * window.1) {
                out.push((kind, std::mem::replace(&mut piece, vec![a])));
            }
            piece.push(b);
        }
        out.push((kind, piece));
    }
    out.retain(|(_, run)| length(run) > 0.02 * window.1);
    out.sort_by_key(|(kind, _)| "gct".find(*kind));
    let scale = 100.0 / window.1;
    for (_, run) in &mut out {
        run.iter_mut().for_each(|p| *p = (*p - window.0) * scale);
    }
    out
}

fn length(run: &[Vec2]) -> f64 {
    run.windows(2).map(|p| p[0].distance(p[1])).sum()
}

/// The same run with `count` points at equal steps along it.
fn evened(run: &[Vec2], count: usize) -> Vec<Vec2> {
    let whole = length(run);
    let (mut out, mut at, mut gone) = (vec![run[0]], 0, 0.0);
    for i in 1..count {
        let goal = whole * i as f64 / (count - 1) as f64;
        while at + 2 < run.len() && gone + run[at].distance(run[at + 1]) < goal {
            gone += run[at].distance(run[at + 1]);
            at += 1;
        }
        let step = run[at].distance(run[at + 1]);
        let part = if step > 0.0 {
            ((goal - gone) / step).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push(run[at] + (run[at + 1] - run[at]) * part);
    }
    out
}

/// How far a run is from the straight way between its ends.
fn sag(run: &[Vec2]) -> f64 {
    let (a, b) = (run[0], run[run.len() - 1]);
    let d = b - a;
    let whole = d.length().max(1e-9);
    run.iter()
        .map(|p| ((p.x - a.x) * d.y - (p.y - a.y) * d.x).abs() / whole)
        .fold(0.0, f64::max)
}

fn picture(plate: &Plate) -> String {
    let drawn: Vec<Vec<Stroke>> = (0..FRAMES)
        .filter_map(|i| {
            let mut c = (plate.make)();
            let built = (plate.build)(&mut c, plate, i as f64 / FRAMES as f64);
            if let Err(error) = built {
                eprintln!("{} {i}: {error}", plate.id);
                return None;
            }
            Some(strokes(&build_scene(&c).unwrap(), plate.window))
        })
        .collect();
    let Some(first) = drawn.first() else {
        return format!("\"{}\":{{\"kinds\":\"\",\"frames\":[]}}", plate.id);
    };
    let kinds: String = first.iter().map(|s| s.0).collect();
    let same: Vec<&Vec<Stroke>> = drawn
        .iter()
        .filter(|f| f.iter().map(|s| s.0).eq(kinds.chars()))
        .collect();
    if same.len() < FRAMES {
        eprintln!("{}: {} of {FRAMES} frames are alike", plate.id, same.len());
    }
    let counts: Vec<usize> = (0..first.len())
        .map(|i| {
            let most = same.iter().map(|f| sag(&f[i].1)).fold(0.0, f64::max);
            match most {
                m if m < 0.4 => 2,
                m if m < 30.0 => 13,
                _ => 33,
            }
        })
        .collect();
    let frames: Vec<String> = same
        .iter()
        .map(|frame| {
            let runs = frame.iter().zip(&counts).map(|((_, run), count)| {
                let places = evened(run, *count).into_iter();
                let numbers = places
                    .flat_map(|p| [p.x, p.y])
                    .map(|v| format!("{}", v.round() as i64));
                format!("[{}]", numbers.collect::<Vec<_>>().join(","))
            });
            format!("[{}]", runs.collect::<Vec<_>>().join(","))
        })
        .collect();
    format!(
        "\"{}\":{{\"kinds\":\"{kinds}\",\"frames\":[{}]}}",
        plate.id,
        frames.join(",")
    )
}

fn main() {
    let all: Vec<String> = plates().iter().map(picture).collect();
    println!("{{{}}}", all.join(",\n"));
}

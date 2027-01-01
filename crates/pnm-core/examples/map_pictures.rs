//! Draws the small pictures of the map of geometries: in each of them the same triangle in its circle, built by the engine.
//!
//! `cargo run -p pnm-core --example map_pictures > apps/web/src/lib/mapPictures.json`
//!
//! A picture is `{ "still": "gc…", "rest": [[x, y, …], …], "kinds": "t…", "frames": [[[x, y, …], …], …] }`: the strokes that are the
//! same in every frame, and those that are not, in the same order and with the same number of points, so that one frame can be
//! moved into the next. A stroke is part of the ground (`g`), the circle (`c`) or the triangle (`t`), or places alone: all there are
//! (`d`) and those that count (`e`), which are others in every frame. The window goes from -100 to 100 each way, y upwards;
//! `box` is how far a rectangle goes that does not fill it.

use pnm_core::export::{build_scene, ScenePath};
use pnm_core::geometry::{
    DomainConfig, DomainKind, GaugeConfig, GaugeKind, GeometryFamily, GeometryModel,
    PolyhedronConfig, PolyhedronKind, SurfaceConfig, SurfaceKind,
};
use pnm_core::origami::FoldCondition;
use pnm_core::planes::{affine::Affine, moulton::Moulton, Built, PlaneConfig};
use pnm_core::style::Style;
use pnm_core::{Construction, GeometryError, History, ObjectId, Vec2};
use std::f64::consts::TAU;

const FRAMES: usize = 8;
const CIRCLE: &str = "#000001";
const TRIANGLE: &str = "#000002";

/// A rectangle about the middle whose sides are glued, the right one turned over or not, the top one or not.
#[derive(Clone, Copy)]
struct Glue {
    width: f64,
    height: f64,
    twisted: bool,
    strip: bool,
}

impl Glue {
    /// The place of `p` in the copy `m` rectangles across and `n` up.
    fn apply(self, (m, n): (i32, i32), p: Vec2) -> Vec2 {
        let y = if self.twisted && m % 2 != 0 {
            -p.y
        } else {
            p.y
        };
        Vec2::new(
            p.x + f64::from(m) * self.width,
            y + f64::from(n) * self.height,
        )
    }
}

/// Where the figure stands in a geometry, and what of it is shown.
struct Plate {
    id: &'static str,
    make: fn() -> Construction,
    /// The middle of the circle, a point on it by its distance and its angle, and the angle the triangle begins at.
    middle: Vec2,
    radius: f64,
    rim: f64,
    start: f64,
    /// The middle of the window and half its side.
    window: (Vec2, f64),
    build: fn(&mut Construction, &Plate, f64) -> Result<(), GeometryError>,
    /// What is there without the figure.
    ground: fn(&Construction) -> Vec<Vec<Vec2>>,
    /// How a rectangle is glued: the figure is drawn in all its copies, and the window is the rectangle.
    glue: Option<Glue>,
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
    let rim = c.add_point(plate.middle + way(plate.rim) * plate.radius)?;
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

/// Where lines have a direction: three of them, and the one circle that touches them all.
fn touched(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    alone(c, plate, turn)?;
    let sides = c.objects().iter().filter(|o| !o.kind.is_point());
    let sides = sides.map(|o| o.id).collect();
    let circle = c.add_built(Built::TouchingCircle, sides, Vec::new())?;
    tag(c, circle, CIRCLE)
}

/// Where lines are circles: the sides of the triangle all go through the middle, as they go through infinity elsewhere.
fn inverted(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let middle = c.add_point(plate.middle)?;
    let rim = c.add_point(plate.middle + way(0.0) * plate.radius)?;
    let circle = c.add_circle(middle, rim)?;
    tag(c, circle, CIRCLE)?;
    let corners = (0..3)
        .map(|i| {
            let angle = plate.start + (turn + f64::from(i)) * TAU / 3.0;
            c.add_point_on(circle, plate.middle + way(angle) * plate.radius)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for i in 0..3 {
        let side = c.add_circle_three(corners[i], corners[(i + 1) % 3], middle)?;
        tag(c, side, TRIANGLE)?;
    }
    Ok(())
}

/// In the tropical plane: the conic through five points and the triangle on it.
fn tropical(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let five = [
        (-1.0, 0.1),
        (-0.4, -0.8),
        (0.9, -0.5),
        (0.7, 0.9),
        (-0.2, 0.8),
    ]
    .map(|(x, y)| c.add_point(plate.middle + Vec2::new(x, y) * plate.radius))
    .into_iter()
    .collect::<Result<Vec<_>, _>>()?;
    let conic = c.add_conic_through(&five)?;
    tag(c, conic, CIRCLE)?;
    let corners = (0..3)
        .map(|i| {
            let angle = plate.start + (turn + f64::from(i)) * TAU / 3.0;
            c.add_point_on(conic, plate.middle + way(angle) * plate.radius)
        })
        .collect::<Result<Vec<_>, _>>()?;
    sides(c, &corners)
}

/// In the p-adic plane: three points as small squares, and the two squares that say how far they are from each other. Two of
/// them go round through the eight outer squares.
fn digits(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let (first, second, third) = (plate.radius, plate.radius * 0.85 / 3.0, plate.rim);
    let round = [
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
        (1, 0),
    ];
    let (x, y) = round[(turn * FRAMES as f64).round() as usize % 8];
    let cell = Vec2::new(f64::from(x), f64::from(y)) * first;
    let apart = Vec2::new(second, second);
    let mut corners = Vec::new();
    for place in [Vec2::ZERO, cell - apart, cell + apart] {
        let corner = c.add_point(place)?;
        let near = c.add_point(place + Vec2::new(third, 0.0))?;
        let square = c.add_circle(corner, near)?;
        tag(c, square, TRIANGLE)?;
        corners.push(corner);
    }
    let triangle = c.add_built(Built::PadicTriangle, corners, Vec::new())?;
    tag(c, triangle, CIRCLE)
}

/// In a universe: two galaxies, and a signal that goes from one to the other and back.
fn galaxies(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let start = 0.5 + 0.6 * (1.0 - (turn * TAU).cos());
    for side in [-1.0, 1.0] {
        let event = c.add_point(Vec2::new(side * plate.radius, start))?;
        let galaxy = c.add_built(Built::Galaxy, vec![event], Vec::new())?;
        let light = c.add_null_line(event, u8::from(side > 0.0))?;
        tag(c, galaxy, CIRCLE)?;
        tag(c, light, TRIANGLE)?;
    }
    Ok(())
}

/// About a black hole: on either side a body that falls, and the light from one event of its way.
fn fallers(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    for side in [-1.0, 1.0] {
        let away = plate.radius + 0.9 * (turn * TAU).cos();
        let event = c.add_point(Vec2::new(side * away, 0.0))?;
        let body = c.add_built(Built::Faller, vec![event], Vec::new())?;
        tag(c, body, CIRCLE)?;
        for index in [0, 1] {
            let light = c.add_null_line(event, index)?;
            tag(c, light, TRIANGLE)?;
        }
    }
    Ok(())
}

/// What is in reach of a car that turns to and fro, and its ways to two others.
fn driven(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let mut car = |at: Vec2, heading: f64| {
        let point = c.add_point(at)?;
        c.add_built(Built::Car, vec![point], vec![heading])
    };
    let heading = TAU / 4.0 + 0.5 * (turn * TAU).sin();
    let middle = car(plate.middle, heading)?;
    let others = [
        car(Vec2::new(-2.2, 1.4), TAU / 2.0)?,
        car(Vec2::new(2.2, 1.4), 0.0)?,
    ];
    let region = c.add_built(Built::InReach, vec![middle], vec![plate.radius])?;
    tag(c, region, CIRCLE)?;
    for other in others {
        let way = c.add_built(Built::Drive, vec![middle, other], Vec::new())?;
        tag(c, way, TRIANGLE)?;
    }
    Ok(())
}

/// What a geometry with a module of its own answers, as runs; what begins them is told by `skip` numbers.
fn asked(c: &Construction, what: &str, with: &[f64], skip: usize) -> Vec<Vec<Vec2>> {
    let all = c.ask_plane(what, with);
    all.split(|v| v.is_nan())
        .map(|run| run.get(skip..).unwrap_or_default())
        .map(|run| {
            run.as_chunks::<2>()
                .0
                .iter()
                .map(|p| Vec2::new(p[0], p[1]))
                .collect()
        })
        .filter(|run: &Vec<Vec2>| run.len() > 1)
        .collect()
}

/// On paper the sides of the triangle are creases.
fn creased(c: &mut Construction, plate: &Plate, turn: f64) -> Result<(), GeometryError> {
    let corners = (0..3)
        .map(|i| {
            let angle = plate.start + (turn + f64::from(i)) * TAU / 3.0;
            c.add_point(plate.middle + way(angle) * plate.radius)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for i in 0..3 {
        let ends = [corners[i], corners[(i + 1) % 3]];
        let crease = c.add_fold(ends.map(|point| FoldCondition::Through { point }).into(), 0)?;
        tag(c, crease, TRIANGLE)?;
    }
    Ok(())
}

/// The finite plane: all its places, and the circles about the middle one, one in each frame.
fn finite() -> String {
    let c = Construction::new_finite();
    let whole = |from: i32| (from..=from + 20).map(f64::from);
    let all: Vec<Vec2> = whole(-10)
        .flat_map(|y| whole(-10).map(move |x| Vec2::new(x, y)))
        .filter(|p| c.finite_nearest(*p) == *p)
        .collect();
    let far = all
        .iter()
        .fold(Vec2::ZERO, |m, p| Vec2::new(m.x.max(p.x), m.y.max(p.y)));
    let near = all
        .iter()
        .fold(far, |m, p| Vec2::new(m.x.min(p.x), m.y.min(p.y)));
    let middle = c.finite_nearest((near + far) * 0.5);
    let scale = 88.0 / (far.x - near.x) * 2.0;
    let put = |p: Vec2| (p - (near + far) * 0.5) * scale;
    let ground: Vec<Vec2> = all.iter().map(|p| put(*p)).collect();
    let frames: Vec<String> = [
        (1.0, 0.0),
        (1.0, 1.0),
        (2.0, 1.0),
        (2.0, 0.0),
        (2.0, 2.0),
        (3.0, 0.0),
    ]
    .into_iter()
    .map(|(x, y)| {
        let [_, dots] = c.finite_preview(true, middle, middle + Vec2::new(x, y));
        let ring: Vec<Vec2> = dots.chunks(2).map(|p| put(Vec2::new(p[0], p[1]))).collect();
        format!("[{}]", numbers(&ring))
    })
    .collect();
    format!(
        "\"finite\":{{\"still\":\"d\",\"rest\":[{}],\"kinds\":\"e\",\"frames\":[{}]}}",
        numbers(&ground),
        frames.join(",")
    )
}

fn numbers(run: &[Vec2]) -> String {
    let all = run.iter().flat_map(|p| [p.x, p.y]);
    let all: Vec<String> = all.map(|v| (v.round() as i64).to_string()).collect();
    format!("[{}]", all.join(","))
}

fn surface(kind: SurfaceKind, size: f64) -> Construction {
    let mut c = Construction::new();
    let config = SurfaceConfig {
        kind,
        size,
        outline: if kind == SurfaceKind::Wheel {
            pnm_core::wheel::outline("vase").unwrap()
        } else {
            Default::default()
        },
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

fn ring(middle: Vec2, radius: f64) -> Vec<Vec2> {
    (0..=96)
        .map(|i| middle + way(f64::from(i) * TAU / 96.0) * radius)
        .collect()
}

fn cayley_klein(k1: f64, k2: f64) -> Construction {
    let mut c = Construction::new_cayley_klein(k1, k2).unwrap();
    c.set_model(GeometryModel::CayleyKleinConformal).unwrap();
    c
}

/// The light through the middle, which every observer finds equally fast.
fn light(_: &Construction) -> Vec<Vec<Vec2>> {
    let end = |x: f64, y: f64| Vec2::new(x, y) * 9.0;
    vec![
        vec![end(-1.0, -1.0), end(1.0, 1.0)],
        vec![end(-1.0, 1.0), end(1.0, -1.0)],
    ]
}

fn paper(c: &Construction) -> Vec<Vec<Vec2>> {
    let mut outline = c.paper_sheet().unwrap().outline;
    outline.push(outline[0]);
    vec![outline]
}

fn domain(c: &Construction) -> Vec<Vec<Vec2>> {
    let mut outline = c.geometry.domain.unwrap().domain().unwrap().outline();
    outline.push(outline[0]);
    vec![outline]
}

fn plates() -> Vec<Plate> {
    let zero = Vec2::ZERO;
    let at = Vec2::new;
    let plate = |id, make, middle, radius, start, window| Plate {
        id,
        make,
        middle,
        radius,
        rim: 0.0,
        start,
        window,
        build: inscribed,
        ground: |_| Vec::new(),
        glue: None,
    };
    let glued = |id, make, twisted, strip| Plate {
        glue: Some(Glue {
            width: 12.0,
            height: 8.0,
            twisted,
            strip,
        }),
        ..plate(id, make, zero, 2.1, 0.4, (zero, 6.0))
    };
    let flat: fn() -> Construction = Construction::new;
    let up = std::f64::consts::FRAC_PI_2;
    let normed = |id, make| plate(id, make, zero, 1.0, up, (zero, 1.1));
    // A circle about an event: on both sides in time, or in space.
    let moment = |id, make| Plate {
        rim: 1.2,
        ..plate(id, make, zero, 0.8, 0.9, (zero, 1.5))
    };
    let event = |id, make| Plate {
        ground: light,
        ..plate(id, make, zero, 0.8, 0.9, (zero, 1.9))
    };
    vec![
        plate("euclidean", flat, zero, 1.0, up, (zero, 1.1)),
        Plate {
            ground: |_| vec![ring(Vec2::ZERO, 1.0)],
            ..plate(
                "hyperbolic",
                Construction::new_hyperbolic,
                zero,
                0.74,
                up,
                (zero, 1.04),
            )
        },
        plate(
            "spherical",
            Construction::new_spherical,
            zero,
            0.8,
            up,
            (zero, 0.88),
        ),
        moment("co_minkowski", || cayley_klein(-1.0, 0.0)),
        moment("galilean", || {
            Construction::new_cayley_klein(0.0, 0.0).unwrap()
        }),
        moment("co_euclidean", || cayley_klein(1.0, 0.0)),
        event("de_sitter", || cayley_klein(-1.0, -1.0)),
        event("minkowski", Construction::new_minkowski),
        event("anti_de_sitter", || cayley_klein(1.0, -1.0)),
        normed("lp", || {
            Construction::new_normed(GaugeConfig::lp(1.0)).unwrap()
        }),
        normed("hexagonal", || {
            Construction::new_normed(GaugeConfig {
                kind: GaugeKind::Hexagon,
                ..GaugeConfig::lp(0.0)
            })
            .unwrap()
        }),
        Plate {
            ground: domain,
            ..plate(
                "hilbert",
                || Construction::new_hilbert(DomainConfig::of(DomainKind::Triangle)).unwrap(),
                zero,
                0.3,
                up,
                (at(0.0, 0.25), 0.96),
            )
        },
        Plate {
            ground: |c| {
                c.riemann_holes()
                    .iter()
                    .map(|(_, h)| h[3..].chunks(2).map(|p| Vec2::new(p[0], p[1])).collect())
                    .collect()
            },
            ..plate(
                "holes",
                || holes(false),
                at(1.25, 0.8),
                1.45,
                0.6,
                (at(0.9, 0.55), 2.1),
            )
        },
        Plate {
            ground: |_| vec![ring(Vec2::ZERO, 0.05)],
            ..plate(
                "strings",
                || holes(true),
                at(0.7, 0.2),
                1.6,
                0.6,
                (at(0.5, 0.1), 1.9),
            )
        },
        Plate {
            ground: |_| vec![ring(Vec2::ZERO, 1.0)],
            ..plate(
                "wormhole",
                || surface(SurfaceKind::Wormhole, 1.0),
                at(2.1, 1.1),
                1.3,
                0.6,
                (at(1.15, 0.6), 2.5),
            )
        },
        Plate {
            ground: |_| [0.7, 1.5, 2.4, 3.4].map(|r| ring(Vec2::ZERO, r)).into(),
            ..plate(
                "wheel",
                || surface(SurfaceKind::Wheel, 1.0),
                at(1.2, 0.8),
                1.5,
                0.6,
                (at(0.6, 0.4), 2.6),
            )
        },
        plate(
            "polyhedral",
            polyhedron,
            at(0.3, 0.1),
            1.0,
            0.6,
            (at(0.0, 0.0), 2.3),
        ),
        glued(
            "torus",
            || Construction::new_glued(GeometryFamily::Torus).unwrap(),
            false,
            false,
        ),
        glued(
            "mobius",
            || Construction::new_glued(GeometryFamily::Mobius).unwrap(),
            true,
            true,
        ),
        glued(
            "klein_bottle",
            || Construction::new_glued(GeometryFamily::KleinBottle).unwrap(),
            true,
            false,
        ),
        Plate {
            build: inverted,
            ..plate(
                "inversive",
                Construction::new_inversive,
                zero,
                1.0,
                up,
                (zero, 2.06),
            )
        },
        Plate {
            build: in_conic,
            ..plate(
                "projective",
                Construction::new_projective,
                zero,
                0.8,
                up,
                (zero, 1.3),
            )
        },
        Plate {
            build: in_conic,
            ..plate(
                "affine",
                || Construction::new_plane(PlaneConfig::Affine(Affine::default())),
                zero,
                1.0,
                1.3,
                (zero, 1.45),
            )
        },
        Plate {
            build: alone,
            ground: |_| vec![vec![Vec2::new(0.0, -9.0), Vec2::new(0.0, 9.0)]],
            ..plate(
                "moulton",
                || Construction::new_plane(PlaneConfig::Moulton(Moulton { bend: 2.5 })),
                at(0.1, 0.1),
                1.0,
                1.3,
                (zero, 1.5),
            )
        },
        Plate {
            build: touched,
            ..plate(
                "laguerre",
                || Construction::new_plane(PlaneConfig::Laguerre(Default::default())),
                zero,
                1.0,
                1.3,
                (zero, 1.25),
            )
        },
        Plate {
            ground: |c| asked(c, "sides", &[], 0),
            ..plate(
                "double_torus",
                || Construction::new_plane(PlaneConfig::DoubleTorus(Default::default())),
                at(0.3, 0.2),
                2.3,
                0.6,
                (zero, 5.6),
            )
        },
        Plate {
            build: tropical,
            ..plate(
                "tropical",
                || Construction::new_plane(PlaneConfig::Tropical(Default::default())),
                zero,
                2.0,
                1.3,
                (zero, 3.6),
            )
        },
        Plate {
            build: digits,
            // The places of the last digit, and of the one before it.
            rim: 10.0 * (1.0 - 0.85 / 3.0) / 2.0 * (0.85 / 3.0) * (0.85 / 3.0),
            ground: |c| asked(c, "grid", &[-5.0, -5.0, 5.0, 5.0, 30.0], 1),
            ..plate(
                "padic",
                || Construction::new_plane(PlaneConfig::Padic(Default::default())),
                zero,
                10.0 * (1.0 - 0.85 / 3.0) / 2.0,
                0.0,
                (zero, 5.2),
            )
        },
        Plate {
            build: galaxies,
            ground: |c| asked(c, "grid", &[-3.2, 0.0, 3.2, 6.4, 1.0], 1),
            ..plate(
                "universe",
                || Construction::new_plane(PlaneConfig::Universe(Default::default())),
                at(0.0, 2.2),
                1.0,
                0.0,
                (at(0.0, 3.2), 3.2),
            )
        },
        Plate {
            build: fallers,
            ground: |c| {
                let mut lines = asked(c, "grid", &[-3.2, -3.2, 3.2, 3.2, 1.0], 1);
                lines.push(vec![Vec2::new(0.0, -3.2), Vec2::new(0.0, 3.2)]);
                lines
            },
            ..plate(
                "horizon",
                || {
                    Construction::new_plane(PlaneConfig::Horizon(
                        pnm_core::planes::horizon::Horizon {
                            mass: 0.5,
                            penrose: 0.0,
                        },
                    ))
                },
                zero,
                1.5,
                0.0,
                (zero, 3.2),
            )
        },
        Plate {
            build: driven,
            ..plate(
                "car",
                || Construction::new_plane(PlaneConfig::Car(Default::default())),
                at(0.0, -1.6),
                2.6,
                0.0,
                (zero, 2.6),
            )
        },
        Plate {
            build: creased,
            ground: paper,
            ..plate(
                "origami",
                Construction::new_origami,
                zero,
                1.5,
                1.3,
                (zero, 4.2),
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

/// The figure of a glued rectangle in every copy that can be seen, beside its corner.
fn glued_copies(runs: Vec<Stroke>, glue: Glue) -> Vec<Stroke> {
    let decks = (-1..=0).flat_map(|m| (-1..=0).map(move |n| (m, n)));
    let decks: Vec<_> = decks.filter(|(_, n)| !glue.strip || *n == 0).collect();
    let corner = Vec2::new(4.6, if glue.strip { 0.9 } else { 2.5 });
    let figure: Vec<Stroke> = runs.into_iter().filter(|r| r.0 != 'g').collect();
    decks
        .iter()
        .flat_map(|deck| {
            let put = |p: &Vec2| glue.apply(*deck, *p + corner);
            figure
                .iter()
                .map(move |(kind, run)| (*kind, run.iter().map(put).collect()))
        })
        .collect()
}

/// What a scene draws, cut to the window: the pieces that hang together are one stroke.
fn strokes(c: &Construction, plate: &Plate) -> Vec<Stroke> {
    let (scene, window) = (&build_scene(c).unwrap(), plate.window);
    let kind = |style: &Style| match style.color.as_deref() {
        Some(CIRCLE) => 'c',
        Some(TRIANGLE) => 't',
        _ => 'g',
    };
    let mut runs: Vec<Stroke> = Vec::new();
    // The regions of a car have their borders among the others.
    let twice = |path: &&ScenePath| path.filled && plate.id == "car";
    for path in scene.paths.iter().filter(|path| !twice(path)) {
        let mut whole: Vec<Vec<Vec2>> = Vec::new();
        for run in &path.runs {
            match whole.last_mut() {
                Some(w) if w[w.len() - 1].distance(run[0]) < 1e-6 * window.1 => w.extend(&run[1..]),
                _ => whole.push(run.clone()),
            }
        }
        runs.extend(whole.into_iter().map(|run| (kind(&path.style), run)));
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
    if let Some(glue) = plate.glue {
        runs = glued_copies(runs, glue);
    }
    runs.extend((plate.ground)(c).into_iter().map(|run| ('g', run)));
    let mut out: Vec<Stroke> = Vec::new();
    for (kind, run) in runs {
        // The picture itself is cut at the sides of the rectangle, where the next copy goes on.
        if plate.glue.is_some() {
            out.push((kind, run));
            continue;
        }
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
    let whole = d.length();
    if whole < 1.0 {
        // It comes back to where it began.
        return run.iter().map(|p| p.distance(a)).fold(0.0, f64::max);
    }
    run.iter()
        .map(|p| ((p.x - a.x) * d.y - (p.y - a.y) * d.x).abs() / whole)
        .fold(0.0, f64::max)
}

fn picture(plate: &Plate) -> String {
    let drawn: Vec<Vec<Stroke>> = (0..=FRAMES)
        .filter_map(|i| {
            let mut c = (plate.make)();
            let built = (plate.build)(&mut c, plate, i as f64 / FRAMES as f64);
            if let Err(error) = built {
                eprintln!("{} {i}: {error}", plate.id);
                return None;
            }
            Some(strokes(&c, plate))
        })
        .collect();
    let Some(first) = drawn.first() else {
        return format!(
            "\"{}\":{{\"still\":\"\",\"rest\":[],\"kinds\":\"\",\"frames\":[]}}",
            plate.id
        );
    };
    let kinds: String = first.iter().map(|s| s.0).collect();
    let same: Vec<&Vec<Stroke>> = drawn
        .iter()
        .filter(|f| f.iter().map(|s| s.0).eq(kinds.chars()))
        .collect();
    if same.len() <= FRAMES {
        eprintln!("{}: only {} frames are alike", plate.id, same.len());
    }
    let counts: Vec<usize> = (0..first.len())
        .map(|i| {
            let most = same.iter().map(|f| sag(&f[i].1)).fold(0.0, f64::max);
            match most {
                m if m < 0.4 => 2,
                m if m < 30.0 => 13,
                _ => 41,
            }
        })
        .collect();
    let frames: Vec<Vec<String>> = same
        .iter()
        .map(|frame| {
            let runs = frame.iter().zip(&counts);
            runs.map(|((_, run), count)| numbers(&evened(run, *count)))
                .collect()
        })
        .collect();
    // What is the same in every frame is told once.
    let still: Vec<bool> = (0..first.len())
        .map(|i| frames.iter().all(|f| f[i] == frames[0][i]))
        .collect();
    let part = |frame: &[String], is: bool| {
        let strokes = frame.iter().zip(&still).filter(|(_, s)| **s == is);
        let strokes: Vec<&str> = strokes.map(|(run, _)| run.as_str()).collect();
        format!("[{}]", strokes.join(","))
    };
    let named = |is: bool| -> String {
        let kinds = kinds.chars().zip(&still).filter(|(_, s)| **s == is);
        kinds.map(|(kind, _)| kind).collect()
    };
    let moving: Vec<String> = frames.iter().map(|f| part(f, false)).collect();
    // Half the sides of the rectangle, where it is not the whole window.
    let sides = plate.glue.map_or(String::new(), |g| {
        format!(
            "\"box\":[100,{}],",
            (100.0_f64 * g.height / g.width).round()
        )
    });
    format!(
        "\"{}\":{{{sides}\"still\":\"{}\",\"rest\":{},\"kinds\":\"{}\",\"frames\":[{}]}}",
        plate.id,
        named(true),
        part(&frames[0], true),
        named(false),
        moving.join(",")
    )
}

fn main() {
    let mut all: Vec<String> = plates().iter().map(picture).collect();
    all.push(finite());
    println!("{{{}}}", all.join(",\n"));
}

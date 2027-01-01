//! The export scene of a hyperbolic, spherical or projective document.
//!
//! It is built from the same geometry the canvas draws: geodesics as polylines, circles and arcs as
//! their images in the model, and the model's own boundary (disk rim, equator or line at infinity).
//! As on the canvas these geometries have no grid or axes.

use std::collections::BTreeMap;

use crate::elliptic::{PEN_DOWN, PEN_UP, RING};
use crate::export::{arc_run, clip_parameters, runs_within, Scene, SceneCircle, SceneLine};
use crate::export::{ScenePath, ScenePoint, ScenePolygon};
use crate::geometry::{GeometryFamily, GeometryModel};
use crate::inversive::FLOW_OPACITY;
use crate::pconstruct::INFINITE_REACH;
use crate::{Construction, Dash, ObjectId, ObjectKind, Style, Vec2};

/// Amber of the line at infinity, as on screen.
const INFINITY_COLOR: &str = "#d9a441";

/// Farther out than this from the origin, a point or curve of the stereographic view does not widen
/// the frame: the south pole itself is infinitely far away.
const SPHERE_FRAME_REACH: f64 = 20.0;

/// Curves of the sphere widen the frame up to this distance, so ordinary great circles are not cut.
const SPHERE_CURVE_REACH: f64 = 8.0;

const WIDTH_PX: f64 = 1200.0;

/// The boundary circle of the model, when it has one.
fn rim(construction: &Construction) -> Option<SceneCircle> {
    // The half plane is bounded by a line and the gnomonic view by nothing.
    if matches!(
        construction.geometry.model,
        GeometryModel::UpperHalfPlane | GeometryModel::Gnomonic
    ) {
        return None;
    }
    let style = match construction.geometry.family {
        GeometryFamily::Hyperbolic => Style {
            width: Some(1.6),
            opacity: Some(0.6),
            ..Style::default()
        },
        GeometryFamily::Spherical | GeometryFamily::Elliptic => Style {
            width: Some(1.4),
            dash: Dash::Dashed,
            opacity: Some(0.45),
            ..Style::default()
        },
        GeometryFamily::Projective if construction.projective_disk() => Style {
            color: Some(INFINITY_COLOR.into()),
            width: Some(2.0),
            ..Style::default()
        },
        // The boundary at negative curvature, the equator of the sphere at positive.
        GeometryFamily::Curvature => Style {
            width: Some(1.5),
            dash: match construction.curvature() {
                Some(k) if k > 0.0 => Dash::Dashed,
                _ => Dash::default(),
            },
            opacity: Some(0.5),
            ..Style::default()
        },
        _ => return None,
    };
    Some(SceneCircle {
        center: Vec2::ZERO,
        radius: match construction.geometry.family {
            GeometryFamily::Curvature => construction.curvature_rim()?,
            _ => construction.curvature_rim().unwrap_or(1.0),
        },
        style,
    })
}

/// A point the chart cannot hold: one at infinity in the projective chart.
fn at_infinity(p: Vec2) -> bool {
    p.x.abs().max(p.y.abs()) >= INFINITE_REACH / 2.0
}

pub(crate) fn scene(construction: &Construction) -> Scene {
    let family = construction.geometry.family;
    let disk = construction.projective_disk();
    // The picture is made in the model the document is shown in.
    let map = construction.view_map();
    let positions = construction.view_positions(map);
    let circles = construction.view_circles(map);
    let arcs = construction.view_arcs(map);
    let straights = construction.straight_geometries();
    let conics = construction.view_conics(map);
    let rim = rim(construction);

    // A bent plane is drawn as large as its curvature makes it.
    let size = construction.view_map().factor();
    let (frame_reach, curve_reach) = (SPHERE_FRAME_REACH * size, SPHERE_CURVE_REACH * size);
    let framing = |p: Vec2| match family {
        GeometryFamily::Spherical | GeometryFamily::Elliptic => p.length() <= frame_reach,
        // Moved, some of the figure may be next to infinity.
        GeometryFamily::Inversive if !map.is_plain() => p.length() <= frame_reach,
        _ => !at_infinity(p),
    };
    let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let grow = |lo: &mut Vec2, hi: &mut Vec2, p: Vec2| {
        *lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        *hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    };
    // A plane of chosen curvature is framed round its figure, like the Euclidean one.
    let bent = matches!(
        family,
        GeometryFamily::Curvature
            | GeometryFamily::Normed
            | GeometryFamily::Hilbert
            | GeometryFamily::Riemannian
            | GeometryFamily::Inversive
    ) || construction.own_plane().is_some();
    // The domain of a Hilbert geometry is always in the picture.
    let domain: Vec<Vec2> = construction
        .metric_boundary()
        .chunks(2)
        .map(|p| Vec2::new(p[0], p[1]))
        .collect();
    domain.iter().for_each(|p| grow(&mut lo, &mut hi, *p));
    // So is all of the net of a solid.
    let net = construction.polyhedron_net();
    let corners = net.iter().flat_map(|n| n.faces.iter().flatten());
    corners.for_each(|p| grow(&mut lo, &mut hi, *p));
    if rim.is_some() && !bent {
        grow(&mut lo, &mut hi, Vec2::new(-size, -size));
        grow(&mut lo, &mut hi, Vec2::new(size, size));
    }
    let model = construction.geometry.model;
    let half_plane = model == GeometryModel::UpperHalfPlane;
    let gnomonic = model == GeometryModel::Gnomonic;
    if half_plane {
        grow(&mut lo, &mut hi, Vec2::new(-2.0 * size, 0.0));
        grow(&mut lo, &mut hi, Vec2::new(2.0 * size, 2.5 * size));
    } else if gnomonic {
        grow(&mut lo, &mut hi, Vec2::new(-1.5 * size, -1.5 * size));
        grow(&mut lo, &mut hi, Vec2::new(1.5 * size, 1.5 * size));
    }
    // The disks show everything inside their rim, so only the other views grow with the figure.
    let open =
        family == GeometryFamily::Spherical || (family == GeometryFamily::Elliptic && gnomonic);
    if open || half_plane || bent || (family == GeometryFamily::Projective && !disk) {
        positions
            .values()
            .filter(|p| framing(**p))
            .for_each(|p| grow(&mut lo, &mut hi, *p));
        for (center, radius) in circles.values() {
            if center.length() + radius <= frame_reach {
                grow(&mut lo, &mut hi, *center + Vec2::new(*radius, *radius));
                grow(&mut lo, &mut hi, *center - Vec2::new(*radius, *radius));
            }
        }
    }

    // The polylines are made as fine as the finished picture needs, so their scale is read off the frame.
    let span = if lo.is_finite() && hi.is_finite() {
        (hi.x - lo.x).max(hi.y - lo.y).max(2.0)
    } else {
        10.0
    };
    let curves: BTreeMap<ObjectId, Vec<f64>> = construction
        .view_curves(map, WIDTH_PX / span, 0.25)
        .into_iter()
        .collect();
    let curves: BTreeMap<ObjectId, Vec<Vec2>> = curves
        .into_iter()
        .map(|(id, flat)| (id, flat.chunks(2).map(|p| Vec2::new(p[0], p[1])).collect()))
        .collect();
    if open || half_plane {
        curves
            .values()
            .flatten()
            .filter(|p| p.length() <= curve_reach)
            .for_each(|p| grow(&mut lo, &mut hi, *p));
    }
    if bent {
        // Segments, circles and polygons have an extent; lines and rays have none.
        curves
            .iter()
            .filter(|(id, _)| {
                construction.get(**id).is_some_and(|o| {
                    o.kind.is_circle()
                        || matches!(
                            o.kind,
                            ObjectKind::Segment { .. }
                                | ObjectKind::Polygon { .. }
                                | ObjectKind::Hole { .. }
                        )
                })
            })
            .flat_map(|(_, run)| run)
            .filter(|p| p.length() <= frame_reach)
            .for_each(|p| grow(&mut lo, &mut hi, *p));
        if let Some(rim) = &rim {
            // The rim is in the picture unless it is far larger than the figure.
            let extent = if lo.is_finite() && hi.is_finite() {
                lo.length().max(hi.length())
            } else {
                0.0
            };
            if rim.radius <= (extent * 1.5).max(3.0) {
                grow(&mut lo, &mut hi, Vec2::new(-rim.radius, -rim.radius));
                grow(&mut lo, &mut hi, Vec2::new(rim.radius, rim.radius));
            }
        }
    }
    if !lo.is_finite() || !hi.is_finite() {
        lo = Vec2::new(-5.0, -4.0);
        hi = Vec2::new(5.0, 4.0);
    }
    let least = match &rim {
        Some(_) if bent => 0.3,
        Some(_) => 0.12,
        None => 1.0,
    };
    let pad = Vec2::new(
        ((hi.x - lo.x) * 0.06).max(least),
        ((hi.y - lo.y) * 0.06).max(least),
    );
    let (min, max) = (lo - pad, hi + pad);

    let mut scene = Scene {
        min,
        max,
        regions: Vec::new(),
        textures: Vec::new(),
        points: Vec::new(),
        lines: Vec::new(),
        circles: rim.into_iter().collect(),
        polygons: Vec::<ScenePolygon>::new(),
        paths: Vec::new(),
        texts: Vec::new(),
        shapes: Vec::new(),
    };
    if half_plane {
        scene.lines.push(SceneLine {
            ends: [Vec2::new(min.x, 0.0), Vec2::new(max.x, 0.0)],
            style: Style {
                width: Some(1.6),
                opacity: Some(0.6),
                ..Style::default()
            },
        });
    }
    if !domain.is_empty() {
        scene.paths.push(ScenePath {
            runs: vec![domain],
            filled: false,
            style: Style {
                width: Some(1.6),
                opacity: Some(0.6),
                ..Style::default()
            },
        });
    }
    if let Some(net) = &net {
        let edge = |runs: Vec<Vec<Vec2>>, dash: Dash| ScenePath {
            runs,
            filled: false,
            style: Style {
                width: Some(1.6),
                dash,
                opacity: Some(0.6),
                ..Style::default()
            },
        };
        let cuts = net.cuts.iter().flat_map(|c| [c.first, c.second]);
        let cuts = cuts.map(|c| c.to_vec()).collect();
        scene.paths.push(edge(cuts, Dash::default()));
        let folds = net.folds.iter().map(|f| f.to_vec()).collect();
        scene.paths.push(edge(folds, Dash::Dashed));
    }
    let ideal_ids = construction.ideal_points();
    // The point at infinity of an inversive plane stands at the edge.
    let inset = (max - min) * 0.03;
    let rim_points: BTreeMap<ObjectId, Vec2> = if family == GeometryFamily::Inversive {
        let marks = construction.rim_points(map.motion(), min + inset, max - inset);
        marks.into_iter().collect()
    } else {
        BTreeMap::new()
    };
    for object in construction.objects.iter().filter(|o| !o.hidden) {
        let style = || object.style.clone().unwrap_or_default();
        if object.kind.is_point() {
            let on_rim = rim_points.get(&object.id);
            let Some(&position) = on_rim.or_else(|| positions.get(&object.id)) else {
                continue;
            };
            let label = object
                .label
                .clone()
                .unwrap_or_else(|| format!("P{}", object.id.0));
            let free = matches!(object.kind, ObjectKind::Point { .. });
            // Ideal points, points at infinity and the rim of the projective disk are drawn hollow.
            let (position, ideal) = if at_infinity(position) {
                (on_frame(position, min, max), true)
            } else {
                (position, on_rim.is_some() || ideal_ids.contains(&object.id))
            };
            // In a plane of Laguerre a point can have grown to a circle.
            if let Some(run) = curves.get(&object.id) {
                let runs = run.split(|p| !p.x.is_finite()).map(<[Vec2]>::to_vec);
                scene.paths.push(ScenePath {
                    runs: runs.collect(),
                    filled: false,
                    style: style(),
                });
            }
            let mut places = vec![position];
            // Opposite rim points of the projective disk are one point, so it is drawn at both.
            if disk && ideal {
                places.push(position * -1.0);
            }
            for place in places {
                scene.points.push(ScenePoint {
                    label: label.clone(),
                    position: place,
                    derived: !free || ideal,
                    style: style(),
                });
            }
        } else if let Some(run) = curves.get(&object.id) {
            if run.len() < 2 {
                continue;
            }
            let filled = matches!(
                object.kind,
                ObjectKind::Polygon { .. } | ObjectKind::Sector { .. } | ObjectKind::Hole { .. }
            );
            // Where the model shows only part of a curve, gaps stand between its runs; a filled outline is
            // closed across them.
            let regions = family == GeometryFamily::Elliptic || construction.own_plane().is_some();
            let runs: Vec<Vec<Vec2>> = if filled && regions {
                // The region and its sides are not the same outline: it is also closed along the rim.
                let (rings, sides) = rings_and_sides(run);
                let unstroked = Style {
                    opacity: Some(0.0),
                    ..style()
                };
                scene.paths.push(ScenePath {
                    runs: rings,
                    filled: true,
                    style: unstroked,
                });
                scene.paths.push(ScenePath {
                    runs: sides,
                    filled: false,
                    style: style(),
                });
                continue;
            } else if filled {
                vec![run.iter().copied().filter(|p| p.x.is_finite()).collect()]
            } else {
                run.split(|p| !p.x.is_finite())
                    .filter(|r| r.len() >= 2)
                    .map(<[Vec2]>::to_vec)
                    .collect()
            };
            // The ways of the flow are the ground of the figure, not part of it.
            let style = || match object.kind {
                ObjectKind::Flow { .. } => Style {
                    width: Some(1.0),
                    opacity: Some(FLOW_OPACITY),
                    ..style()
                },
                _ => style(),
            };
            scene.paths.push(ScenePath {
                runs,
                filled,
                style: style(),
            });
            if object.style.as_ref().is_some_and(|s| s.arrow)
                && matches!(object.kind, ObjectKind::Segment { .. })
            {
                scene.paths.push(arrowhead(run, min, max, style()));
            }
        } else if let Some(&(center, radius)) = circles.get(&object.id) {
            scene.circles.push(SceneCircle {
                center,
                radius,
                style: style(),
            });
        } else if let Some(&arc) = arcs.get(&object.id) {
            let filled = matches!(object.kind, ObjectKind::Sector { .. });
            scene.paths.push(ScenePath {
                runs: vec![arc_run(arc, filled)],
                filled,
                style: style(),
            });
        } else if let Some(g) = straights.get(&object.id) {
            if let Some((t0, t1)) = clip_parameters(g.origin, g.direction, g.min, g.max, min, max) {
                scene.lines.push(SceneLine {
                    ends: [g.origin + g.direction * t0, g.origin + g.direction * t1],
                    style: style(),
                });
            }
        } else if let Some(run) = conics.get(&object.id) {
            // The line at infinity of the projective chart is drawn round the edge, like its points.
            let runs = if object.kind.is_straight() && run.iter().all(|p| at_infinity(*p)) {
                vec![run.iter().map(|p| on_frame(*p, min, max)).collect()]
            } else {
                runs_within(run, min, max)
            };
            if !runs.is_empty() {
                scene.paths.push(ScenePath {
                    runs,
                    filled: false,
                    style: style(),
                });
            }
        }
    }
    scene
}

/// An elliptic region's outline as the closed rings to fill and the runs to stroke, which leave out what
/// lies along the rim.
fn rings_and_sides(run: &[Vec2]) -> (Vec<Vec<Vec2>>, Vec<Vec<Vec2>>) {
    let rings = run
        .split(|p| !p.x.is_finite() && p.y == RING)
        .map(|ring| ring.iter().copied().filter(|p| p.x.is_finite()).collect())
        .filter(|ring: &Vec<Vec2>| ring.len() >= 3)
        .collect();
    let mut sides = Vec::new();
    let mut side: Vec<Vec2> = Vec::new();
    let mut along_rim = false;
    let mut last = None;
    for p in run {
        if p.x.is_finite() {
            last = Some(*p);
            if !along_rim {
                side.push(*p);
            }
            continue;
        }
        if side.len() >= 2 {
            sides.push(std::mem::take(&mut side));
        }
        side.clear();
        along_rim = p.y == PEN_UP;
        if p.y == PEN_DOWN {
            side.extend(last);
        }
    }
    if side.len() >= 2 {
        sides.push(side);
    }
    (rings, sides)
}

/// Where a point at infinity is shown: on the edge of the picture, in its direction from the middle.
fn on_frame(point: Vec2, min: Vec2, max: Vec2) -> Vec2 {
    let middle = (min + max) * 0.5;
    let half = (max - min) * 0.5;
    let length = point.length();
    let direction = Vec2::new(point.x / length, point.y / length);
    let reach = (half.x * 0.94 / direction.x.abs()).min(half.y * 0.94 / direction.y.abs());
    middle + direction * reach
}

/// The head of a vector, along the last stretch of its curve.
fn arrowhead(run: &[Vec2], min: Vec2, max: Vec2, style: Style) -> ScenePath {
    let tip = run[run.len() - 1];
    let before = run[run.len() - 2];
    let along = before - tip;
    let back = along * (1.0 / along.length().max(f64::MIN_POSITIVE));
    let size = (max.x - min.x).max(max.y - min.y) * 0.035;
    let side = Vec2::new(-back.y, back.x);
    let base = tip + back * size;
    ScenePath {
        runs: vec![vec![
            tip,
            base + side * (size * 0.38),
            base - side * (size * 0.38),
            tip,
        ]],
        filled: true,
        style,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{build_scene, to_pdf, to_svg, to_tikz, ExportOptions};

    fn every_format(c: &Construction) -> (String, String, Vec<u8>) {
        let options = ExportOptions::default();
        (
            to_svg(c, &options).unwrap(),
            to_tikz(c, &options).unwrap(),
            to_pdf(c, &options).unwrap(),
        )
    }

    #[test]
    fn hyperbolic_lines_export_as_arcs_inside_the_boundary_circle() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.5)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
        c.add_line(a, b).unwrap();
        let scene = build_scene(&c).unwrap();
        assert_eq!(scene.circles.len(), 1, "the boundary circle");
        assert_eq!(scene.paths.len(), 1);
        let run = &scene.paths[0].runs[0];
        assert!(run.len() > 8, "a geodesic off a diameter is curved");
        assert!(run.iter().all(|p| p.length() <= 1.0 + 1e-9));
        assert!(scene.min.x > -1.3 && scene.max.x < 1.3);
        let (svg, tikz, pdf) = every_format(&c);
        assert!(
            svg.contains("<polyline") && !svg.contains("<line "),
            "{svg}"
        );
        assert!(!tikz.contains("grid"));
        assert!(pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn the_half_plane_export_has_an_axis_and_no_rim() {
        let mut c = Construction::new_hyperbolic();
        let a = c.add_point(Vec2::new(0.1, 0.5)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.1)).unwrap();
        c.add_line(a, b).unwrap();
        let rim = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        c.set_model(crate::geometry::GeometryModel::UpperHalfPlane)
            .unwrap();
        let scene = build_scene(&c).unwrap();
        assert!(scene.circles.is_empty());
        assert_eq!(scene.lines.len(), 1, "the axis");
        assert_eq!(scene.lines[0].ends[0].y, 0.0);
        assert!(scene.min.y < 0.0 && scene.max.y < 20.0);
        let at_infinity = scene
            .points
            .iter()
            .find(|p| p.label == format!("P{}", rim.0));
        assert!(at_infinity.is_some_and(|p| p.derived && p.position.y <= scene.max.y));
        let (svg, tikz, pdf) = every_format(&c);
        assert!(!svg.contains("NaN") && !tikz.contains("NaN") && pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn the_gnomonic_export_leaves_out_the_far_hemisphere() {
        let mut c = Construction::new_spherical();
        let a = c.add_point(Vec2::new(0.2, 0.1)).unwrap();
        let b = c.add_point(Vec2::new(-0.3, 0.4)).unwrap();
        let far = c.add_point(Vec2::new(2.5, 0.5)).unwrap();
        c.add_segment(a, far).unwrap();
        c.add_polygon(&[a, b, far]).unwrap();
        c.set_model(crate::geometry::GeometryModel::Gnomonic)
            .unwrap();
        let scene = build_scene(&c).unwrap();
        assert!(scene.circles.is_empty());
        assert_eq!(scene.points.len(), 2);
        let (svg, tikz, pdf) = every_format(&c);
        assert!(!svg.contains("NaN") && !tikz.contains("NaN") && pdf.starts_with(b"%PDF"));
    }

    #[test]
    fn spherical_export_keeps_the_frame_when_a_point_is_at_the_south_pole() {
        let mut c = Construction::new_spherical();
        let north = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.2)).unwrap();
        c.add_segment(north, b).unwrap();
        // The antipode of a point near the pole of the projection is far out in the plane.
        let near = c.add_point(Vec2::new(0.02, 0.0)).unwrap();
        c.add_antipode(near).unwrap();
        let scene = build_scene(&c).unwrap();
        assert!(scene.width() < 4.0 && scene.height() < 4.0, "{scene:?}");
        assert!(!scene.circles[0].style.dash.pattern().is_empty(), "equator");
        every_format(&c);
    }

    #[test]
    fn projective_disk_draws_a_point_at_infinity_at_both_ends() {
        let mut c = Construction::new_projective();
        c.geometry.model = crate::geometry::GeometryModel::ProjectiveDisk;
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(0.5, 0.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        c.add_point_at_infinity(line).unwrap();
        let scene = build_scene(&c).unwrap();
        assert_eq!(scene.points.len(), 4);
        assert_eq!(
            scene.circles[0].style.color.as_deref(),
            Some(INFINITY_COLOR)
        );
        every_format(&c);
    }

    #[test]
    fn projective_chart_puts_a_point_at_infinity_on_the_edge() {
        let mut c = Construction::new_projective();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(2.0, 1.0)).unwrap();
        let line = c.add_line(a, b).unwrap();
        let end = c.add_point_at_infinity(line).unwrap();
        let scene = build_scene(&c).unwrap();
        assert!(scene.circles.is_empty());
        assert_eq!(scene.lines.len(), 1);
        let far = scene.points.last().unwrap().position;
        assert!(far.x.abs() <= scene.max.x.abs().max(scene.min.x.abs()));
        assert!(far.y.abs() <= scene.max.y.abs().max(scene.min.y.abs()));
        // The line at infinity runs round the edge.
        let d = c.add_point(Vec2::new(0.0, 2.0)).unwrap();
        let other = c.add_line(a, d).unwrap();
        let top = c.add_point_at_infinity(other).unwrap();
        c.add_line(end, top).unwrap();
        let scene = build_scene(&c).unwrap();
        let run = &scene.paths.last().unwrap().runs[0];
        let (width, height) = (scene.max.x - scene.min.x, scene.max.y - scene.min.y);
        assert!(run.iter().all(|p| {
            let middle = (scene.min + scene.max) * 0.5;
            let (x, y) = (
                (p.x - middle.x).abs() / width,
                (p.y - middle.y).abs() / height,
            );
            (x.max(y) - 0.47).abs() < 1e-9
        }));
        every_format(&c);
    }
}

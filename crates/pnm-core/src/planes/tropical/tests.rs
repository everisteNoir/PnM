use super::super::PlaneConfig;
use super::*;
use crate::geometry::GeometryFamily;
use crate::history::History;

/// Numbers that look drawn by lot, always the same ones.
struct Dice(u64);

impl Dice {
    /// From -6 to 6 in steps of `grid`, or anywhere between when that is 0.
    fn number(&mut self, grid: f64) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let share = (self.0 >> 33) as f64 / (1u64 << 31) as f64;
        let number = 12.0 * share - 6.0;
        if grid > 0.0 {
            (number / grid).round() * grid
        } else {
            number
        }
    }

    fn place(&mut self, grid: f64) -> Vec2 {
        Vec2::new(self.number(grid), self.number(grid))
    }

    fn curve(&mut self, degree: usize, grid: f64) -> Poly {
        let numbers: Vec<f64> = (0..terms_of(degree)).map(|_| self.number(grid)).collect();
        Poly::new(&numbers).unwrap()
    }
}

/// Grids put many places in special position, among them those whose rounding is not exact.
const GRIDS: [f64; 4] = [0.0, 1.0, 0.5, 0.1];

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn plane(thin: f64) -> Construction {
    Construction::new_plane(PlaneConfig::Tropical(Tropical { thin, roof: None }))
}

fn points(c: &mut Construction, places: &[(f64, f64)]) -> Vec<ObjectId> {
    let add = |(x, y): &(f64, f64)| c.add_point(v(*x, *y)).unwrap();
    places.iter().map(add).collect()
}

/// By how much the largest term is ahead of the next: nothing on the curve.
fn off(poly: &Poly, p: Vec2) -> f64 {
    let mut terms: Vec<f64> = (0..poly.numbers().len()).map(|k| poly.term(k, p)).collect();
    terms.sort_by(f64::total_cmp);
    terms[terms.len() - 1] - terms[terms.len() - 2]
}

#[test]
fn a_line_goes_through_its_two_places() {
    // (0, 0) is on the ray to the left of the vertex (1, 0), and (2, 1) one step up its slanted one.
    assert_eq!(corner(v(0.0, 0.0), v(2.0, 1.0)), v(1.0, 0.0));
    // One to the lower right of the other: to the right and down.
    assert_eq!(corner(v(0.0, 2.0), v(3.0, 0.0)), v(3.0, 2.0));
    // In special position the vertex is at one of the two.
    assert_eq!(corner(v(0.0, 0.0), v(2.0, 0.0)), v(2.0, 0.0));
    assert_eq!(corner(v(0.0, 0.0), v(0.0, 2.0)), v(0.0, 2.0));
    assert_eq!(corner(v(0.0, 0.0), v(2.0, 2.0)), v(0.0, 0.0));
    let mut dice = Dice(1);
    for grid in GRIDS {
        for _ in 0..200 {
            let (a, b) = (dice.place(grid), dice.place(grid));
            let line = Poly::line(corner(a, b));
            assert!(off(&line, a) < 1e-12 && off(&line, b) < 1e-12);
            // The rule of Cramer says the same.
            let by_rule = Poly::through(&[a, b]).unwrap();
            for (m, n) in line.numbers().iter().zip(by_rule.numbers()) {
                assert!((m - n).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn two_lines_meet_once_in_every_position() {
    let meet = |a: Vec2, b: Vec2| Poly::line(a).meetings(&Poly::line(b));
    // The ray to the left of (2, 1) crosses the slanted one of (0, 0).
    assert_eq!(meet(v(0.0, 0.0), v(2.0, 1.0)), vec![(v(1.0, 1.0), 1)]);
    // These have a ray in common. Moved a little up or down, one meets the other near (0, 0).
    assert_eq!(meet(v(0.0, 0.0), v(3.0, 0.0)), vec![(v(0.0, 0.0), 1)]);
    // And a line meets itself at its vertex.
    assert_eq!(meet(v(1.0, 2.0), v(1.0, 2.0)), vec![(v(1.0, 2.0), 1)]);
}

#[test]
fn curves_meet_as_often_as_the_product_of_their_degrees() {
    let mut dice = Dice(2);
    for grid in GRIDS {
        for _ in 0..60 {
            for (d, e) in [(1, 1), (1, 2), (2, 2), (1, 3), (2, 3), (3, 3)] {
                let (a, b) = (dice.curve(d, grid), dice.curve(e, grid));
                let all = a.meetings(&b);
                let times: i32 = all.iter().map(|(_, times)| times).sum();
                assert_eq!(times as usize, d * e, "{a:?} {b:?}");
                for (p, _) in all {
                    assert!(off(&a, p) < 1e-9 && off(&b, p) < 1e-9);
                }
            }
        }
    }
}

#[test]
fn a_line_touches_a_double_line_twice() {
    // max(0, x, y) twice: max(0, x, y, 2x, x + y, 2y).
    let double = Poly::new(&[0.0; 6]).unwrap();
    let met = double.meetings(&Poly::line(v(2.0, 1.0)));
    assert_eq!(met, vec![(v(1.0, 1.0), 2)]);
    assert!(double.edges().iter().all(|edge| edge.weight == 2));
}

#[test]
fn a_vertex_is_in_balance_and_the_cells_fill_the_triangle() {
    let mut dice = Dice(3);
    for grid in GRIDS {
        for _ in 0..100 {
            for degree in 1..=3 {
                let curve = dice.curve(degree, grid);
                let (edges, vertices) = (curve.edges(), curve.vertices());
                let area: i32 = vertices.iter().map(|(_, area)| area).sum();
                assert_eq!(area as usize, degree * degree);
                for (p, _) in vertices {
                    // The directions in which the edges leave, each as often as its weight.
                    let mut sum = Vec2::ZERO;
                    for edge in &edges {
                        for (end, way) in [(edge.min, 1.0), (edge.max, -1.0)] {
                            if end.is_finite() && edge.place(end).distance(p) < 1e-9 {
                                sum = sum + edge.along * (way * f64::from(edge.weight));
                            }
                        }
                    }
                    assert_eq!(sum, Vec2::ZERO, "{curve:?} {p:?}");
                }
                // To each side there go as many rays as the degree says.
                for side in [v(-1.0, 0.0), v(0.0, -1.0), v(1.0, 1.0)] {
                    let rays = edges.iter().filter(|e| {
                        e.max == f64::INFINITY && e.along == side
                            || e.min == f64::NEG_INFINITY && e.along * -1.0 == side
                    });
                    let rays: i32 = rays.map(|e| e.weight).sum();
                    assert_eq!(rays as usize, degree);
                }
            }
        }
    }
}

#[test]
fn a_conic_goes_through_any_five_places_and_a_cubic_through_any_nine() {
    let mut dice = Dice(4);
    for grid in GRIDS {
        for count in [5, 9] {
            for _ in 0..100 {
                let places: Vec<Vec2> = (0..count).map(|_| dice.place(grid)).collect();
                let curve = Poly::through(&places).unwrap();
                for p in &places {
                    assert!(off(&curve, *p) < 1e-9, "{places:?}");
                }
                // The order of the places does not matter.
                let turned: Vec<Vec2> = places.iter().rev().copied().collect();
                let again = Poly::through(&turned).unwrap();
                for (m, n) in curve.numbers().iter().zip(again.numbers()) {
                    assert!((m - n).abs() < 1e-9);
                }
            }
        }
    }
}

#[test]
fn a_held_place_stays_on_the_curve_and_has_its_parameter() {
    let mut dice = Dice(5);
    for _ in 0..200 {
        for degree in 1..=3 {
            let curve = dice.curve(degree, 0.0);
            let near = dice.place(0.0);
            let parameter = curve.nearest(near).unwrap();
            let p = curve.place(parameter).unwrap();
            assert!(off(&curve, p) < 1e-7);
            let again = curve.place(curve.nearest(p).unwrap()).unwrap();
            assert!(again.distance(p) < 1e-7);
            // Whatever the parameter, there is a place.
            for k in 0..curve.range() as usize {
                let p = curve.place(k as f64 + 0.3).unwrap();
                assert!(off(&curve, p) < 1e-9, "{curve:?} {k}");
            }
        }
    }
}

#[test]
fn a_held_place_passes_from_one_edge_to_another_without_a_jump() {
    // The edge between 1 and xy on x + y = -c becomes a point at c = 0, and the one between x and y grows from it. The
    // place half way along it is at (-c/2, -c/2) all the time.
    for c in [1.0, 0.25, 1e-3, 0.0, -1e-3, -0.25, -1.0] {
        let curve = Poly::new(&[0.0, 0.0, 0.0, -9.0, c, -9.0]).unwrap();
        // The fourth pair: 1 with x, y, x² and then xy.
        let p = curve.place(3.5).unwrap();
        assert!(p.distance(v(-c / 2.0, -c / 2.0)) < 1e-12, "{c} {p:?}");
    }
    // The double edge between 1 and x² on x = 0 splits into those of x with each, on x = ±a.
    for a in [-1.0, -1e-3, 0.0, 1e-3, 1.0] {
        let curve = Poly::new(&[0.0, a, -3.0, 0.0, -3.0, -3.0]).unwrap();
        let p = curve.place(2.5).unwrap();
        // Half of all of the ray is one step from its end at y = 3/2, where 2y - 3 is 0.
        assert!(p.distance(v((-a).min(0.0), 0.5)) < 1e-12, "{a} {p:?}");
    }
}

#[test]
fn a_held_place_does_not_jump_when_terms_on_one_line_overtake_each_other() {
    // x² and x³ are equal on x = 0, where 1 and x are both 1 larger, and one of these a little more than the other. Of the
    // three lines x = c - 1, 1/2, 1/2 on which the largest of the four changes, the third belongs to x² and x³.
    for c in [1.0 - 1e-6, 1.0, 1.0 + 1e-6] {
        let curve = Poly::new(&[c, 1.0, -9.0, 0.0, -9.0, -9.0, 0.0, -9.0, -9.0, -9.0]).unwrap();
        // The pairs with 1, x and y are 9 + 8 + 7, and then x² with xy, y², x³.
        let p = curve.place(26.5).unwrap();
        assert!((p.x - 0.5).abs() < 1e-5, "{c} {p:?}");
    }
    // y and x²y are equal on x = 0, xy is 1 larger there, and 1 and y² are equal at y = 0 and c larger.
    let low = -9.0;
    for c in [1.0 - 1e-6, 1.0, 1.0 + 1e-6] {
        let curve = Poly::new(&[c, low, 0.0, low, 1.0, c, low, 0.0, low, low]).unwrap();
        // The pairs with 1 and x are 9 + 8, and then y with x², xy, y², x³, x²y.
        let p = curve.place(21.5).unwrap();
        assert!(p.distance(v(-1.0, 0.0)) < 1e-5, "{c} {p:?}");
    }
}

#[test]
fn a_held_place_never_jumps_while_a_curve_changes() {
    let (mut dice, steps) = (Dice(11), 800);
    for grid in GRIDS {
        for degree in [2, 3, 3] {
            let [from, to] = [0, 1].map(|_| dice.curve(degree, grid));
            let at = |step: usize| {
                let share = step as f64 / steps as f64;
                let numbers = from.numbers().iter().zip(to.numbers());
                let between: Vec<f64> = numbers.map(|(a, b)| a + (b - a) * share).collect();
                Poly::new(&between).unwrap()
            };
            let change = from.numbers().iter().zip(to.numbers());
            let change = change.map(|(a, b)| (a - b).abs()).fold(0.0, f64::max) / steps as f64;
            for k in 0..from.range() as usize {
                let places = (0..=steps).map(|s| at(s).place(k as f64 + 0.3).unwrap());
                let places: Vec<Vec2> = places.collect();
                for (step, pair) in places.windows(2).enumerate() {
                    // No place goes more than some tens of times as far as the numbers do.
                    let far = pair[0].distance(pair[1]);
                    assert!(
                        far < 60.0 * change,
                        "{grid} {from:?} {to:?} {k} {step} {far}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_picture_of_a_line_is_an_ordinary_one_on_logarithmic_axes() {
    // At the base e the line with the vertex (1, -1) is the image of ±x/e ±e y = 1.
    let sides = amoeba::sides(&Poly::line(v(1.0, -1.0)), 1.0, 0.005);
    assert_eq!(sides.len(), 3);
    for side in &sides {
        assert!(side.len() > 10);
        for p in &side[1..side.len() - 1] {
            let [x, y] = [(p.x - 1.0).exp(), (p.y + 1.0).exp()];
            let sums = [(x - y - 1.0) / x, (y - x - 1.0) / y, x + y - 1.0];
            assert!(sums.iter().any(|s| s.abs() < 1e-4), "{p:?}");
        }
    }
}

#[test]
fn the_picture_closes_on_the_tropical_one() {
    let mut dice = Dice(6);
    for _ in 0..20 {
        for degree in 1..=3 {
            let curve = dice.curve(degree, 0.0);
            let many = (terms_of(degree) as f64).ln();
            let mut before = f64::INFINITY;
            for base in [0.5, 0.1, 0.02] {
                let mut farthest: f64 = 0.0;
                for p in amoeba::sides(&curve, base, 0.002).iter().flatten() {
                    let on = curve.place(curve.nearest(*p).unwrap()).unwrap();
                    farthest = farthest.max(on.distance(*p));
                }
                assert!(farthest <= base * many + 1e-3, "{farthest} {base}");
                assert!(farthest < before);
                before = farthest;
            }
        }
    }
}

#[test]
fn a_figure_is_built_drawn_and_kept_in_a_file() {
    let mut c = plane(1.0);
    let ids = points(
        &mut c,
        &[
            (-3.0, 1.0),
            (2.0, 2.5),
            (0.0, -2.0),
            (3.0, -1.0),
            (-1.0, 3.0),
        ],
    );
    let conic = c.add_conic_through(&ids).unwrap();
    let line = c.add_line(ids[0], ids[1]).unwrap();
    let segment = c.add_segment(ids[2], ids[3]).unwrap();
    let triangle = c.add_polygon(&ids[..3]).unwrap();
    let numbers = vec![0.0, 1.0, 1.0, -2.0, 1.0, -2.0];
    let curve = c
        .add_built(Built::TropicalCurve, Vec::new(), numbers)
        .unwrap();
    assert!(c
        .add_built(Built::TropicalCurve, Vec::new(), vec![0.0; 4])
        .is_err());
    // A line and a conic have two meetings, two conics four.
    for index in 0..2 {
        c.add_intersection(line, conic, index).unwrap();
    }
    assert!(c.add_intersection(line, conic, 2).is_err());
    let last = c.add_intersection(conic, curve, 3).unwrap();
    assert!(c.add_intersection(conic, curve, 4).is_err());
    let held = c.add_point_on(curve, v(2.0, 2.0)).unwrap();
    assert!(c.add_circle(ids[0], ids[1]).is_err());
    assert!(c.add_midpoint(ids[0], ids[1]).is_err());

    let curves: HashMap<_, _> = c
        .view_curves(c.view_map(), 50.0, 0.25)
        .into_iter()
        .collect();
    // Three rays, with a mark between them.
    assert_eq!(curves[&line].len(), 3 * 4 + 2 * 2);
    // From (0, -2) right to (2, -2) and up the slope to (3, -1).
    assert_eq!(curves[&segment], [0.0, -2.0, 2.0, -2.0, 3.0, -1.0]);
    assert!(curves[&triangle].len() >= 2 * 4);

    let back = Construction::from_json(&c.to_json().unwrap()).unwrap();
    assert_eq!(back, c);
    for id in [last, held] {
        assert_eq!(back.positions()[&id], c.positions()[&id]);
    }
    crate::export::to_svg(&c, &Default::default()).unwrap();
    for thin in [0.0, 0.5] {
        let config = PlaneConfig::Tropical(Tropical { thin, roof: None });
        let soft = c.with_plane(config).unwrap();
        // The picture changes and the figure does not.
        assert_eq!(soft.positions(), c.positions());
        crate::export::to_svg(&soft, &Default::default()).unwrap();
    }
    let config = PlaneConfig::Tropical(Tropical {
        thin: 1.5,
        roof: None,
    });
    assert!(c.with_plane(config).is_err());
}

#[test]
fn what_is_asked_of_a_curve() {
    let mut c = plane(1.0);
    // max(0, x, y, 2x - 2, x + y + 1, 2y - 2).
    let numbers = vec![0.0, 0.0, 0.0, -2.0, 1.0, -2.0];
    let curve = c
        .add_built(Built::TropicalCurve, Vec::new(), numbers)
        .unwrap();
    let id = f64::from(curve.0);
    // A smooth conic has four vertices, six rays and three other edges.
    let edges = c.ask_plane("edges", &[id]);
    assert_eq!(edges.len(), 9 * 10);
    let rays = edges.chunks(10).filter(|e| e[5] == f64::INFINITY).count();
    assert_eq!(rays, 6);
    let vertices = c.ask_plane("vertices", &[id]);
    assert_eq!(vertices.len(), 4 * 3);
    assert!(vertices.chunks(3).all(|v| v[2] == 1.0));
    // The edge of 1 and xy goes from (0, -1) to (-1, 0): one step.
    let middle = edges.chunks(10).find(|e| e[..4] == [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(middle.unwrap()[5], 1.0);
    let terms = c.ask_plane("terms", &[id, -9.0, -9.0, 9.0, 9.0]);
    assert_eq!(terms.len(), 6 * 5);
    assert!(terms.iter().all(|n| n.is_finite()));
    let line = c.ask_plane("preview", &[1.0, 0.0, 0.0, 2.0, 1.0]);
    assert_eq!(line.len(), 16);
    // Right to the vertex (1, 0), and up the slope.
    let segment = c.ask_plane("preview", &[0.0, 0.0, 0.0, 2.0, 1.0]);
    assert_eq!(segment, [0.0, 0.0, 1.0, 0.0, 2.0, 1.0]);
    assert!(c
        .ask_plane("preview", &[3.0, 0.0, 0.0, 2.0, 1.0])
        .is_empty());
    assert!(c.ask_plane("something", &[id]).is_empty());
}

#[test]
fn a_smooth_cubic_has_one_closed_region() {
    // The term of (i, j) is 3 (i + j) - (i² + ij + j²): every cell is a triangle of area 1/2, 9 of them fill the triangle
    // of side 3, and 3 · 3 of their 18 edges are on its sides.
    let numbers = [0.0, 2.0, 2.0, 2.0, 3.0, 2.0, 0.0, 2.0, 2.0, 0.0];
    let curve = Poly::new(&numbers).unwrap();
    assert_eq!(curve.vertices().len(), 9);
    assert_eq!(curve.edges().len(), 18);
    let rays = |e: &&Edge| e.max - e.min == f64::INFINITY;
    assert_eq!(curve.edges().iter().filter(rays).count(), 9);
    // The region of xy is a hexagon that touches no side of the window.
    let middle = curve.region(4, v(-9.0, -9.0), v(9.0, 9.0));
    assert_eq!(middle.len(), 6);
    assert!(middle.iter().all(|(_, other)| other.is_some()));
}

#[test]
fn a_curve_is_pulled_by_its_edges_and_vertices() {
    let mut c = plane(1.0);
    let mut history = History::new();
    let numbers = vec![0.0, 0.0, 0.0, -2.0, 1.0, -2.0];
    let kinds = vec![ObjectKind::Built {
        what: Built::TropicalCurve,
        of: Vec::new(),
        numbers,
    }];
    let id = history.add_built(&mut c, kinds).unwrap()[0];
    let before = c.clone();
    let vertex = |c: &Construction, at: Vec2| {
        let all = c.ask_plane("vertices", &[f64::from(id.0)]);
        let found = all.chunks(3).any(|p| v(p[0], p[1]).distance(at) < 1e-9);
        found
    };
    // The three terms 1, x and xy are equal at (0, -1), and then at (1, 0).
    assert!(vertex(&c, v(0.0, -1.0)));
    history.begin_gesture();
    let held = v(0.05, -1.05);
    for share in [0.2, 0.7, 1.0] {
        let to = held + v(1.0, 1.0) * share;
        history.pull_built(&mut c, id, held, to, 0.3).unwrap();
    }
    assert!(vertex(&c, v(1.0, 0.0)));
    // All of it was one step.
    assert!(history.undo(&mut c));
    assert_eq!(c, before);
    // The edge of 1 and x stands on x = 0. Pulled by half to the right it is on x = 1/2.
    history.begin_gesture();
    let (from, to) = (v(0.0, -5.0), v(0.5, -4.0));
    history.pull_built(&mut c, id, from, to, 0.1).unwrap();
    let edges = c.ask_plane("edges", &[f64::from(id.0)]);
    let upright = edges.chunks(10).find(|e| e[..4] == [0.0, 0.0, 1.0, 0.0]);
    assert!((upright.unwrap()[6] - 0.5).abs() < 1e-12);
    assert!(c.set_numbers(id, vec![0.0; 10]).is_err());
    assert!(c.set_numbers(id, vec![1e12; 6]).is_err());
}

#[test]
fn the_roof_rises_from_the_flat_picture() {
    let mut c = plane(1.0);
    let ids = points(&mut c, &[(0.0, 0.0), (2.0, 1.0), (3.0, 3.0)]);
    c.add_line(ids[0], ids[1]).unwrap();
    let flat = c.plane_items(0.0);
    let heights = |items: &[Item]| {
        let mut out = Vec::new();
        for item in items {
            match &item.kind {
                ItemKind::Point { position } => out.push(position.z),
                ItemKind::Polyline { runs } => out.extend(runs.iter().flatten().map(|p| p.z)),
                ItemKind::Polygon { ring } => out.extend(ring.iter().map(|p| p.z)),
                _ => {}
            }
        }
        out
    };
    assert!(heights(&flat).iter().all(|z| *z == 0.0));
    // A name that is hidden is not written here either; the point stays.
    let style = crate::Style {
        name_hidden: true,
        ..Default::default()
    };
    c.set_style(ids[0], Some(style)).unwrap();
    let items = c.plane_items(0.0);
    let name = |id: ObjectId| &items.iter().find(|i| i.id == Some(id.0)).unwrap().label;
    assert!(name(ids[0]).is_none() && name(ids[1]).is_some());
    let risen = c.plane_items(1.0);
    // The three faces of max(0, x - 1, y): one level, two sloped.
    let faces = risen
        .iter()
        .filter(|i| matches!(i.kind, ItemKind::Polygon { .. }));
    assert_eq!(faces.count(), 3);
    // (3, 3) is two over the largest of x - 1, y and 0, that is 3, half as high in space.
    let top = risen
        .iter()
        .find(|i| i.id == Some(ids[2].0))
        .map(|i| i.kind.clone());
    let at = Vec3::new(3.0, 3.0, 1.5);
    assert_eq!(top, Some(ItemKind::Point { position: at }));
    // A ray straight down at a place finds it again.
    let down = Vec3::new(0.0, 0.0, -1.0);
    for (x, y) in [(3.0, 3.0), (-2.0, 1.0), (-4.0, -4.0)] {
        let under = c.plane_under(Vec3::new(x, y, 50.0), down).unwrap();
        assert!(under.distance(v(x, y)) < 1e-9);
    }
    // Halfway up everything is half as high.
    let half = heights(&c.plane_items(0.5));
    assert!(half
        .iter()
        .zip(heights(&risen))
        .all(|(h, z)| (2.0 * h - z).abs() < 1e-9));
}

#[test]
fn it_is_entered_from_the_flat_plane_and_left_again() {
    let mut c = Construction::new();
    let ids = points(
        &mut c,
        &[
            (-2.0, 1.0),
            (3.0, -1.0),
            (0.0, 2.0),
            (1.0, -2.0),
            (-1.0, -1.5),
        ],
    );
    let (one, two) = (
        c.add_line(ids[0], ids[1]).unwrap(),
        c.add_line(ids[2], ids[3]).unwrap(),
    );
    let met = c.add_intersection(one, two, 0).unwrap();
    let held = c.add_point_on(one, v(1.0, 0.0)).unwrap();
    c.add_conic_through(&ids).unwrap();
    c.add_midpoint(ids[0], ids[1]).unwrap();
    let blocked = c.switched(GeometryFamily::Tropical, false).unwrap();
    assert_eq!(blocked.unwrap_err().objects.len(), 1);
    let tropical = c.switched(GeometryFamily::Tropical, true).unwrap().unwrap();
    assert_eq!(tropical.objects().len(), c.objects().len() - 1);
    for id in [met, held] {
        assert!(tropical.positions().contains_key(&id));
    }
    let flat = tropical.switched(GeometryFamily::Euclidean, false).unwrap();
    assert_eq!(flat.unwrap().objects().len(), c.objects().len() - 1);
}

//! Live 3D constructions: the 2D toolset lifted to space. Free points carry (x, y, z); every other
//! object is derived from earlier ones (smaller ids), so moving a point moves everything built on it.
//! [`Construction::solid_items`] turns the current state into drawable [`Item`]s for the 3D view.

use crate::space::{circle_run, Item, ItemKind, Vec3};
use crate::{Construction, GeometryError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};

pub type SolidId = u32;

/// Most live 3D objects in one document.
pub const MAX_SOLIDS: usize = 5_000;
const MAX_BASE: usize = 64;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum SolidKind {
    Point {
        position: Vec3,
    },
    Midpoint {
        a: SolidId,
        b: SolidId,
    },
    /// A point given by a formula over slider values and other 3D points, written as GeoGebra does
    /// (`(t * B) + ((1 - t) * A)`). `refs` binds each point name in the formula to an earlier object.
    ExprPoint {
        expr: String,
        refs: Vec<(String, SolidId)>,
    },
    Segment {
        a: SolidId,
        b: SolidId,
    },
    Line {
        a: SolidId,
        b: SolidId,
    },
    Ray {
        a: SolidId,
        b: SolidId,
    },
    /// Line through `through` parallel to the straight object `line`.
    ParallelLine {
        through: SolidId,
        line: SolidId,
    },
    /// Line through `through` perpendicular to `plane`.
    PerpLine {
        through: SolidId,
        plane: SolidId,
    },
    /// Plane through three points.
    Plane {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    /// Plane through `through` perpendicular to the direction `a` to `b`.
    PerpPlane {
        through: SolidId,
        a: SolidId,
        b: SolidId,
    },
    /// Plane through `through` parallel to `plane`.
    ParallelPlane {
        through: SolidId,
        plane: SolidId,
    },
    Sphere {
        center: SolidId,
        through: SolidId,
    },
    SphereRadius {
        center: SolidId,
        radius: f64,
    },
    /// Circle through three points.
    Circle {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    Polygon {
        vertices: Vec<SolidId>,
    },
    /// Pyramid over a planar base polygon with the given apex.
    Pyramid {
        base: Vec<SolidId>,
        apex: SolidId,
    },
    /// Prism over a base polygon, translated by the vector from `base[0]` to `top`.
    Prism {
        base: Vec<SolidId>,
        top: SolidId,
    },
    /// Cube with edge `a`-`b`, standing on the side of the plane `a b c` that `c` is on.
    Cube {
        a: SolidId,
        b: SolidId,
        c: SolidId,
    },
    LinePlane {
        line: SolidId,
        plane: SolidId,
    },
    PlanePlane {
        a: SolidId,
        b: SolidId,
    },
    /// `index` (0 or 1) picks the nearer-first intersection along the line.
    LineSphere {
        line: SolidId,
        sphere: SolidId,
        index: u8,
    },
    PlaneSphere {
        plane: SolidId,
        sphere: SolidId,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Solid {
    pub id: SolidId,
    pub kind: SolidKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// A point that leaves a trail as it moves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trace: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cat {
    Point,
    Straight,
    Plane,
    Sphere,
}

impl SolidKind {
    fn category(&self) -> Option<Cat> {
        use SolidKind::*;
        match self {
            Point { .. }
            | Midpoint { .. }
            | ExprPoint { .. }
            | LinePlane { .. }
            | LineSphere { .. } => Some(Cat::Point),
            Segment { .. }
            | Line { .. }
            | Ray { .. }
            | ParallelLine { .. }
            | PerpLine { .. }
            | PlanePlane { .. } => Some(Cat::Straight),
            Plane { .. } | PerpPlane { .. } | ParallelPlane { .. } => Some(Cat::Plane),
            Sphere { .. } | SphereRadius { .. } => Some(Cat::Sphere),
            _ => None,
        }
    }

    /// What this object is built from, with the kind of object each slot needs.
    fn needs(&self) -> Vec<(SolidId, Cat)> {
        use SolidKind::*;
        let p = Cat::Point;
        match self {
            Point { .. } => vec![],
            ExprPoint { refs, .. } => refs.iter().map(|(_, id)| (*id, p)).collect(),
            Midpoint { a, b } | Segment { a, b } | Line { a, b } | Ray { a, b } => {
                vec![(*a, p), (*b, p)]
            }
            ParallelLine { through, line } => vec![(*through, p), (*line, Cat::Straight)],
            PerpLine { through, plane } | ParallelPlane { through, plane } => {
                vec![(*through, p), (*plane, Cat::Plane)]
            }
            Plane { a, b, c } | Circle { a, b, c } | Cube { a, b, c } => {
                vec![(*a, p), (*b, p), (*c, p)]
            }
            PerpPlane { through, a, b } => vec![(*through, p), (*a, p), (*b, p)],
            Sphere { center, through } => vec![(*center, p), (*through, p)],
            SphereRadius { center, .. } => vec![(*center, p)],
            Polygon { vertices } => vertices.iter().map(|v| (*v, p)).collect(),
            Pyramid { base, apex } => base
                .iter()
                .chain(std::iter::once(apex))
                .map(|v| (*v, p))
                .collect(),
            Prism { base, top } => base
                .iter()
                .chain(std::iter::once(top))
                .map(|v| (*v, p))
                .collect(),
            LinePlane { line, plane } => vec![(*line, Cat::Straight), (*plane, Cat::Plane)],
            PlanePlane { a, b } => vec![(*a, Cat::Plane), (*b, Cat::Plane)],
            LineSphere { line, sphere, .. } => vec![(*line, Cat::Straight), (*sphere, Cat::Sphere)],
            PlaneSphere { plane, sphere } => vec![(*plane, Cat::Plane), (*sphere, Cat::Sphere)],
        }
    }
}

/// A solved object.
#[derive(Debug, Clone)]
enum Value {
    Point(Vec3),
    Straight {
        origin: Vec3,
        dir: Vec3,
        min: f64,
        max: f64,
    },
    Plane {
        center: Vec3,
        normal: Vec3,
        half: f64,
    },
    Sphere {
        center: Vec3,
        radius: f64,
    },
    Circle {
        center: Vec3,
        normal: Vec3,
        radius: f64,
    },
    Shape {
        faces: Vec<Vec<Vec3>>,
        edges: Vec<Vec<Vec3>>,
    },
}

fn basis(n: Vec3) -> Option<(Vec3, Vec3)> {
    let n = n.normalized()?;
    let helper = if n.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let u = n.cross(helper).normalized()?;
    Some((u, n.cross(u)))
}

fn solve(solids: &[Solid], params: &HashMap<String, f64>) -> HashMap<SolidId, Value> {
    let mut out: HashMap<SolidId, Value> = HashMap::new();
    for solid in solids {
        if let Some(value) = evaluate(&solid.kind, &out, params) {
            out.insert(solid.id, value);
        }
    }
    out
}

fn evaluate(
    kind: &SolidKind,
    at: &HashMap<SolidId, Value>,
    params: &HashMap<String, f64>,
) -> Option<Value> {
    use SolidKind::*;
    let point = |id: &SolidId| match at.get(id)? {
        Value::Point(p) => Some(*p),
        _ => None,
    };
    let straight = |id: &SolidId| match at.get(id)? {
        Value::Straight {
            origin,
            dir,
            min,
            max,
        } => Some((*origin, *dir, *min, *max)),
        _ => None,
    };
    let plane = |id: &SolidId| match at.get(id)? {
        Value::Plane {
            center,
            normal,
            half,
        } => Some((*center, *normal, *half)),
        _ => None,
    };
    let sphere = |id: &SolidId| match at.get(id)? {
        Value::Sphere { center, radius } => Some((*center, *radius)),
        _ => None,
    };
    let two = |a: Vec3, b: Vec3, min: f64, max: f64| {
        let dir = b.sub(a);
        (dir.length() > 0.0).then_some(Value::Straight {
            origin: a,
            dir,
            min,
            max,
        })
    };
    let ring = |ids: &[SolidId]| ids.iter().map(&point).collect::<Option<Vec<Vec3>>>();
    let value = match kind {
        Point { position } => Value::Point(*position),
        Midpoint { a, b } => Value::Point(point(a)?.add(point(b)?).scale(0.5)),
        ExprPoint { expr, refs } => {
            let parsed = crate::vecexpr::Expression::parse(expr).ok()?;
            let found = parsed.eval(&|name| {
                if let Some((_, id)) = refs.iter().find(|(n, _)| n == name) {
                    return point(id).map(crate::vecexpr::Value::Point);
                }
                params.get(name).map(|v| crate::vecexpr::Value::Num(*v))
            })?;
            match found {
                crate::vecexpr::Value::Point(p) => Value::Point(p),
                crate::vecexpr::Value::Num(_) => return None,
            }
        }
        Segment { a, b } => two(point(a)?, point(b)?, 0.0, 1.0)?,
        Line { a, b } => two(point(a)?, point(b)?, f64::NEG_INFINITY, f64::INFINITY)?,
        Ray { a, b } => two(point(a)?, point(b)?, 0.0, f64::INFINITY)?,
        ParallelLine { through, line } => {
            let (_, dir, ..) = straight(line)?;
            Value::Straight {
                origin: point(through)?,
                dir,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        PerpLine { through, plane: p } => {
            let (_, normal, _) = plane(p)?;
            Value::Straight {
                origin: point(through)?,
                dir: normal,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        Plane { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let normal = pb.sub(pa).cross(pc.sub(pa)).normalized()?;
            let center = pa.add(pb).add(pc).scale(1.0 / 3.0);
            let far = [pa, pb, pc]
                .iter()
                .map(|p| p.sub(center).length())
                .fold(0.0, f64::max);
            Value::Plane {
                center,
                normal,
                half: (far * 1.5).max(2.0),
            }
        }
        PerpPlane { through, a, b } => {
            let normal = point(b)?.sub(point(a)?).normalized()?;
            Value::Plane {
                center: point(through)?,
                normal,
                half: 3.0,
            }
        }
        ParallelPlane { through, plane: p } => {
            let (_, normal, half) = plane(p)?;
            Value::Plane {
                center: point(through)?,
                normal,
                half,
            }
        }
        Sphere { center, through } => {
            let c = point(center)?;
            let radius = c.sub(point(through)?).length();
            (radius > 0.0).then_some(Value::Sphere { center: c, radius })?
        }
        SphereRadius { center, radius } => (*radius > 0.0).then_some(Value::Sphere {
            center: point(center)?,
            radius: *radius,
        })?,
        Circle { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let (ab, ac) = (pb.sub(pa), pc.sub(pa));
            let n = ab.cross(ac);
            let n2 = n.dot(n);
            if n2 <= 1e-24 {
                return None;
            }
            // Circumcentre of the triangle.
            let center = pa.add(
                n.cross(ab)
                    .scale(ac.dot(ac))
                    .add(ac.cross(n).scale(ab.dot(ab)))
                    .scale(1.0 / (2.0 * n2)),
            );
            Value::Circle {
                center,
                normal: n.normalized()?,
                radius: center.sub(pa).length(),
            }
        }
        Polygon { vertices } => {
            let ring = ring(vertices)?;
            let mut closed = ring.clone();
            closed.push(ring[0]);
            Value::Shape {
                faces: vec![ring],
                edges: vec![closed],
            }
        }
        Pyramid { base, apex } => {
            let ring = ring(base)?;
            let top = point(apex)?;
            let mut faces = vec![ring.clone()];
            let mut edges = vec![];
            for i in 0..ring.len() {
                let next = ring[(i + 1) % ring.len()];
                faces.push(vec![ring[i], next, top]);
                edges.push(vec![ring[i], next]);
                edges.push(vec![ring[i], top]);
            }
            Value::Shape { faces, edges }
        }
        Prism { base, top } => {
            let ring = ring(base)?;
            let shift = point(top)?.sub(ring[0]);
            let upper: Vec<Vec3> = ring.iter().map(|p| p.add(shift)).collect();
            let mut faces = vec![ring.clone(), upper.clone()];
            let mut edges = vec![];
            for i in 0..ring.len() {
                let j = (i + 1) % ring.len();
                faces.push(vec![ring[i], ring[j], upper[j], upper[i]]);
                edges.push(vec![ring[i], ring[j]]);
                edges.push(vec![upper[i], upper[j]]);
                edges.push(vec![ring[i], upper[i]]);
            }
            Value::Shape { faces, edges }
        }
        Cube { a, b, c } => {
            let (pa, pb, pc) = (point(a)?, point(b)?, point(c)?);
            let e1 = pb.sub(pa);
            let edge = e1.length();
            let n = e1.cross(pc.sub(pa)).normalized()?;
            let mut e2 = n.cross(e1);
            if e2.dot(pc.sub(pa)) < 0.0 {
                e2 = e2.scale(-1.0);
            }
            let h = n.scale(edge);
            let base = [pa, pb, pb.add(e2), pa.add(e2)];
            let top: Vec<Vec3> = base.iter().map(|p| p.add(h)).collect();
            let mut faces = vec![base.to_vec(), top.clone()];
            let mut edges = vec![];
            for i in 0..4 {
                let j = (i + 1) % 4;
                faces.push(vec![base[i], base[j], top[j], top[i]]);
                edges.push(vec![base[i], base[j]]);
                edges.push(vec![top[i], top[j]]);
                edges.push(vec![base[i], top[i]]);
            }
            Value::Shape { faces, edges }
        }
        LinePlane { line, plane: p } => {
            let (origin, dir, min, max) = straight(line)?;
            let (center, normal, _) = plane(p)?;
            let denom = normal.dot(dir);
            if denom.abs() <= 1e-12 * dir.length() {
                return None;
            }
            let t = normal.dot(center.sub(origin)) / denom;
            if t < min - 1e-9 || t > max + 1e-9 {
                return None;
            }
            Value::Point(origin.add(dir.scale(t)))
        }
        PlanePlane { a, b } => {
            let ((ca, na, ha), (cb, nb, hb)) = (plane(a)?, plane(b)?);
            let dir = na.cross(nb);
            let len2 = dir.dot(dir);
            if len2 <= 1e-18 {
                return None;
            }
            let (d1, d2) = (na.dot(ca), nb.dot(cb));
            let origin = nb
                .cross(dir)
                .scale(d1)
                .add(dir.cross(na).scale(d2))
                .scale(1.0 / len2);
            let _ = (ha, hb);
            Value::Straight {
                origin,
                dir,
                min: f64::NEG_INFINITY,
                max: f64::INFINITY,
            }
        }
        LineSphere {
            line,
            sphere: s,
            index,
        } => {
            let (origin, dir, min, max) = straight(line)?;
            let (center, radius) = sphere(s)?;
            let f = origin.sub(center);
            let (qa, qb, qc) = (dir.dot(dir), 2.0 * f.dot(dir), f.dot(f) - radius * radius);
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < -1e-12 * (qb * qb).max(4.0 * qa * qc.abs()) {
                return None;
            }
            let root = disc.max(0.0).sqrt();
            let t = if *index == 0 {
                (-qb - root) / (2.0 * qa)
            } else {
                (-qb + root) / (2.0 * qa)
            };
            if t < min - 1e-9 || t > max + 1e-9 {
                return None;
            }
            Value::Point(origin.add(dir.scale(t)))
        }
        PlaneSphere {
            plane: p,
            sphere: s,
        } => {
            let (pc, normal, _) = plane(p)?;
            let (center, radius) = sphere(s)?;
            let d = normal.dot(center.sub(pc));
            let inside = radius * radius - d * d;
            if inside <= 1e-18 {
                return None;
            }
            Value::Circle {
                center: center.sub(normal.scale(d)),
                normal,
                radius: inside.sqrt(),
            }
        }
    };
    let valid = match &value {
        Value::Point(p) => p.is_valid(),
        Value::Straight { origin, dir, .. } => origin.is_valid() && dir.is_valid(),
        Value::Plane { center, normal, .. } => center.is_valid() && normal.is_valid(),
        Value::Sphere { center, radius } => center.is_valid() && radius.is_finite(),
        Value::Circle {
            center,
            normal,
            radius,
        } => center.is_valid() && normal.is_valid() && radius.is_finite(),
        Value::Shape { faces, .. } => faces.iter().flatten().all(|p| p.is_valid()),
    };
    valid.then_some(value)
}

/// Checks ids, dependency order and kinds of dependencies.
pub fn validate(solids: &[Solid]) -> Result<(), GeometryError> {
    let bad = |m: &str| Err(GeometryError::InvalidProject(format!("3D: {m}")));
    if solids.len() > MAX_SOLIDS {
        return bad("too many objects");
    }
    let mut seen: HashMap<SolidId, Option<Cat>> = HashMap::new();
    for solid in solids {
        let kind = &solid.kind;
        match kind {
            SolidKind::Point { position } if !position.is_valid() => {
                return bad("point out of range")
            }
            SolidKind::SphereRadius { radius, .. }
                if !(radius.is_finite()
                    && *radius > 0.0
                    && *radius <= crate::MAX_ABS_COORDINATE) =>
            {
                return bad("sphere radius must be positive")
            }
            SolidKind::LineSphere { index, .. } if *index > 1 => {
                return Err(GeometryError::InvalidIntersectionIndex)
            }
            SolidKind::Polygon { vertices } if !(3..=MAX_BASE).contains(&vertices.len()) => {
                return bad("a polygon needs 3 to 64 points")
            }
            SolidKind::Pyramid { base, .. } | SolidKind::Prism { base, .. }
                if !(3..=MAX_BASE).contains(&base.len()) =>
            {
                return bad("a base needs 3 to 64 points")
            }
            _ => {}
        }
        if seen.contains_key(&solid.id) {
            return bad("duplicate id");
        }
        for (dep, want) in kind.needs() {
            match seen.get(&dep) {
                None => return bad("an object may only use objects created before it"),
                Some(cat) if *cat != Some(want) => {
                    return bad("an object is built from the wrong kind of object")
                }
                _ => {}
            }
        }
        seen.insert(solid.id, kind.category());
    }
    Ok(())
}

/// Fill opacity of a sphere's faces and of its grid lines (faint, like the ground grid).
const SPHERE_FACE_OPACITY: f64 = 0.22;
const SPHERE_GRID_OPACITY: f64 = 0.2;
/// Finer grid layers a sphere offers on top of its base grid (see `Item::detail`).
const SPHERE_GRID_LEVELS: u32 = 2;
/// Faces around the equator and from pole to pole: 24 x 12, 15 degrees each, so the 30 degree grid lines run along face edges.
const SPHERE_LONGITUDES: usize = 24;
const SPHERE_LATITUDES: usize = 12;

/// The faces of a sphere as a polyhedron: quads between the parallels, triangles at the poles.
fn sphere_faces(center: Vec3, radius: f64) -> Vec<Vec<Vec3>> {
    let at = |i: usize, j: usize| {
        let phi = -std::f64::consts::FRAC_PI_2
            + std::f64::consts::PI * i as f64 / SPHERE_LATITUDES as f64;
        let theta =
            std::f64::consts::TAU * (j % SPHERE_LONGITUDES) as f64 / SPHERE_LONGITUDES as f64;
        center.add(Vec3::new(
            radius * phi.cos() * theta.cos(),
            radius * phi.cos() * theta.sin(),
            radius * phi.sin(),
        ))
    };
    let mut faces = Vec::with_capacity(SPHERE_LONGITUDES * SPHERE_LATITUDES);
    for i in 0..SPHERE_LATITUDES {
        for j in 0..SPHERE_LONGITUDES {
            faces.push(if i == 0 {
                vec![at(0, 0), at(1, j + 1), at(1, j)]
            } else if i == SPHERE_LATITUDES - 1 {
                vec![at(i, j), at(i, j + 1), at(i + 1, 0)]
            } else {
                vec![at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]
            });
        }
    }
    faces
}

fn item(id: SolidId, solid: &Solid, kind: ItemKind, opacity: f64) -> Item {
    Item {
        id: Some(id),
        label: solid.label.clone(),
        hidden: solid.hidden,
        color: solid.color.clone(),
        opacity,
        detail: 0,
        kind,
    }
}

impl Construction {
    /// Slider values by name, for formulas.
    fn parameter_values(&self) -> HashMap<String, f64> {
        self.parameters
            .iter()
            .map(|p| (p.name.clone(), p.value))
            .collect()
    }

    /// Turns the trail of a 3D point on or off.
    pub fn set_solid_trace(&mut self, id: SolidId, trace: bool) -> Result<(), GeometryError> {
        self.solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?
            .trace = trace;
        Ok(())
    }

    /// The path of a traced point as the slider it depends on most sweeps its range, drawn as a
    /// polyline. "Most" counts the formulas in its ancestry that mention the slider.
    fn trail(&self, id: SolidId) -> Option<Vec<Vec3>> {
        let mut uses: HashMap<&str, usize> = HashMap::new();
        let mut stack = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(at) = stack.pop() {
            if !seen.insert(at) {
                continue;
            }
            let solid = self.solid(at)?;
            if let SolidKind::ExprPoint { expr, .. } = &solid.kind {
                let names = crate::vecexpr::Expression::parse(expr).ok()?.names();
                for parameter in &self.parameters {
                    if names.contains(&parameter.name) {
                        *uses.entry(parameter.name.as_str()).or_default() += 1;
                    }
                }
            }
            stack.extend(solid.kind.needs().into_iter().map(|(dep, _)| dep));
        }
        let driver = self
            .parameters
            .iter()
            .filter(|p| uses.contains_key(p.name.as_str()) && p.max > p.min)
            .max_by_key(|p| uses[p.name.as_str()])?;
        let mut values = self.parameter_values();
        let mut run = Vec::new();
        const STEPS: u32 = 96;
        for k in 0..=STEPS {
            let v = driver.min + (driver.max - driver.min) * f64::from(k) / f64::from(STEPS);
            values.insert(driver.name.clone(), v);
            if let Some(Value::Point(p)) = solve(&self.solids, &values).get(&id) {
                run.push(*p);
            }
        }
        (run.len() >= 2).then_some(run)
    }

    /// Ids of the 3D points that leave a trail.
    pub fn traced_solids(&self) -> Vec<SolidId> {
        self.solids
            .iter()
            .filter(|s| s.trace)
            .map(|s| s.id)
            .collect()
    }

    fn solid(&self, id: SolidId) -> Option<&Solid> {
        self.solids.iter().find(|s| s.id == id)
    }

    fn push_solid(&mut self, kind: SolidKind) -> Result<SolidId, GeometryError> {
        if self.solids.len() >= MAX_SOLIDS {
            return Err(GeometryError::InvalidProject("too many 3D objects".into()));
        }
        let id = self
            .next_solid_id
            .max(self.solids.iter().map(|s| s.id + 1).max().unwrap_or(1));
        self.solids.push(Solid {
            id,
            kind,
            label: None,
            hidden: false,
            color: None,
            trace: false,
        });
        let params = self.parameter_values();
        let ok = validate(&self.solids).is_ok() && solve(&self.solids, &params).contains_key(&id);
        if !ok {
            let error = validate(&self.solids)
                .err()
                .unwrap_or(GeometryError::DegenerateDefinition);
            self.solids.pop();
            return Err(error);
        }
        self.next_solid_id = id + 1;
        Ok(id)
    }

    /// Adds a 3D object; it is rejected when it is malformed or currently undefined (for example a
    /// plane through three collinear points).
    pub fn add_solid(&mut self, kind: SolidKind) -> Result<SolidId, GeometryError> {
        self.push_solid(kind)
    }

    pub fn add_solid_point(&mut self, position: Vec3) -> Result<SolidId, GeometryError> {
        self.push_solid(SolidKind::Point { position })
    }

    /// Moves a free 3D point.
    pub fn move_solid_point(&mut self, id: SolidId, position: Vec3) -> Result<(), GeometryError> {
        if !position.is_valid() {
            return Err(GeometryError::InvalidCoordinate);
        }
        match self.solids.iter_mut().find(|s| s.id == id) {
            Some(Solid {
                kind: SolidKind::Point { position: slot },
                ..
            }) => {
                *slot = position;
                Ok(())
            }
            Some(_) => Err(GeometryError::InvalidProject(
                "only free 3D points can be moved".into(),
            )),
            None => Err(GeometryError::InvalidProject("no such 3D object".into())),
        }
    }

    /// Removes a 3D object and everything built from it; returns the removed ids.
    pub fn delete_solid(&mut self, id: SolidId) -> Result<Vec<SolidId>, GeometryError> {
        if self.solid(id).is_none() {
            return Err(GeometryError::InvalidProject("no such 3D object".into()));
        }
        let mut gone: BTreeSet<SolidId> = BTreeSet::from([id]);
        for solid in &self.solids {
            if solid.kind.needs().iter().any(|(dep, _)| gone.contains(dep)) {
                gone.insert(solid.id);
            }
        }
        self.solids.retain(|s| !gone.contains(&s.id));
        Ok(gone.into_iter().collect())
    }

    pub fn set_solid_hidden(&mut self, id: SolidId, hidden: bool) -> Result<(), GeometryError> {
        let s = self
            .solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?;
        s.hidden = hidden;
        Ok(())
    }

    pub fn set_solid_label(
        &mut self,
        id: SolidId,
        label: Option<String>,
    ) -> Result<(), GeometryError> {
        if let Some(text) = &label {
            crate::check_label(text)?;
        }
        let s = self
            .solids
            .iter_mut()
            .find(|s| s.id == id)
            .ok_or_else(|| GeometryError::InvalidProject("no such 3D object".into()))?;
        s.label = label;
        Ok(())
    }

    /// Current position of a 3D point (free or derived).
    pub fn solid_point(&self, id: SolidId) -> Option<Vec3> {
        match solve(&self.solids, &self.parameter_values()).get(&id)? {
            Value::Point(p) => Some(*p),
            _ => None,
        }
    }

    /// Drawable items for every live 3D object that is currently defined. `reach` is how far lines
    /// and rays are drawn from their origin.
    pub fn solid_items(&self, reach: f64) -> Vec<Item> {
        let values = solve(&self.solids, &self.parameter_values());
        let mut out = Vec::new();
        for solid in self.solids.iter().filter(|s| s.trace && !s.hidden) {
            if let Some(run) = self.trail(solid.id) {
                let mut trail = Item::polyline(None, vec![run]);
                trail.color = solid.color.clone();
                trail.opacity = 0.55;
                out.push(trail);
            }
        }
        for solid in &self.solids {
            let Some(value) = values.get(&solid.id) else {
                continue;
            };
            let id = solid.id;
            match value {
                Value::Point(p) => {
                    let mut it = item(id, solid, ItemKind::Point { position: *p }, 1.0);
                    if it.label.is_none() {
                        it.label = Some(format!("P{id}"));
                    }
                    out.push(it)
                }
                Value::Straight {
                    origin,
                    dir,
                    min,
                    max,
                } => {
                    let len = dir.length();
                    let (lo, hi) = (min.max(-reach / len), max.min(reach / len));
                    let run = vec![origin.add(dir.scale(lo)), origin.add(dir.scale(hi))];
                    out.push(item(id, solid, ItemKind::Polyline { runs: vec![run] }, 1.0));
                }
                Value::Plane {
                    center,
                    normal,
                    half,
                } => {
                    if let Some((u, v)) = basis(*normal) {
                        let c =
                            |a: f64, b: f64| center.add(u.scale(a * half)).add(v.scale(b * half));
                        let ring = vec![c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
                        out.push(item(id, solid, ItemKind::Polygon { ring }, 0.4));
                    }
                }
                Value::Sphere { center, radius } => {
                    // The surface is a polyhedron of translucent faces (15 degree steps), like any other solid's
                    // faces; a few meridians and parallels on top are drawn as a thin grid, just enough to read
                    // the shape as a ball.
                    for ring in sphere_faces(*center, *radius) {
                        out.push(item(
                            id,
                            solid,
                            ItemKind::Polygon { ring },
                            SPHERE_FACE_OPACITY,
                        ));
                    }
                    // The grid is drawn in layers: level 0 always (every 30 degrees of latitude, 36 of longitude);
                    // each finer level halves the spacing and is shown by the view only when the sphere is large on screen.
                    for level in 0..=SPHERE_GRID_LEVELS {
                        let mut runs = Vec::new();
                        // Parallels: level 0 is every multiple of 30 degrees, level n the odd multiples of 30 / 2^n.
                        let lat_step = std::f64::consts::FRAC_PI_6 / f64::from(1u32 << level);
                        let lat_max = (std::f64::consts::FRAC_PI_2 / lat_step).ceil() as i32;
                        for k in -lat_max..=lat_max {
                            if (level > 0 && k % 2 == 0)
                                || f64::from(k.abs()) * lat_step
                                    >= std::f64::consts::FRAC_PI_2 - 1e-9
                            {
                                continue;
                            }
                            if level == 0 && k.abs() > 2 {
                                continue;
                            }
                            let a = f64::from(k) * lat_step;
                            let ring = radius * a.cos();
                            if ring > 1e-9 {
                                let at = center.add(Vec3::new(0.0, 0.0, radius * a.sin()));
                                runs.extend(circle_run(at, Vec3::new(0.0, 0.0, 1.0), ring, 64));
                            }
                        }
                        // Meridian circles (each is two half-meridians): level 0 every 36 degrees, level n the odd multiples of 36 / 2^n.
                        let lon_step = std::f64::consts::PI / 5.0 / f64::from(1u32 << level);
                        let lon_count = 5 * (1usize << level);
                        for k in 0..lon_count {
                            if level > 0 && k % 2 == 0 {
                                continue;
                            }
                            let t = k as f64 * lon_step;
                            runs.extend(circle_run(
                                *center,
                                Vec3::new(-t.sin(), t.cos(), 0.0),
                                *radius,
                                64,
                            ));
                        }
                        let mut grid =
                            item(id, solid, ItemKind::Polyline { runs }, SPHERE_GRID_OPACITY);
                        grid.detail = level as u8;
                        out.push(grid);
                    }
                }
                Value::Circle {
                    center,
                    normal,
                    radius,
                } => {
                    if let Some(run) = circle_run(*center, *normal, *radius, 96) {
                        out.push(item(id, solid, ItemKind::Polyline { runs: vec![run] }, 1.0));
                    }
                }
                Value::Shape { faces, edges } => {
                    for face in faces {
                        out.push(item(
                            id,
                            solid,
                            ItemKind::Polygon { ring: face.clone() },
                            0.25,
                        ));
                    }
                    out.push(item(
                        id,
                        solid,
                        ItemKind::Polyline {
                            runs: edges.clone(),
                        },
                        1.0,
                    ));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64, z: f64) -> Vec3 {
        Vec3::new(x, y, z)
    }

    #[test]
    fn planes_lines_and_spheres_intersect() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(4.0, 0.0, 0.0)).unwrap();
        let d = c.add_solid_point(v(0.0, 4.0, 0.0)).unwrap();
        let plane = c.add_solid(SolidKind::Plane { a, b, c: d }).unwrap();
        let top = c.add_solid_point(v(1.0, 1.0, 3.0)).unwrap();
        let below = c.add_solid_point(v(1.0, 1.0, -2.0)).unwrap();
        let line = c.add_solid(SolidKind::Line { a: top, b: below }).unwrap();
        let hit = c.add_solid(SolidKind::LinePlane { line, plane }).unwrap();
        assert!(c.solid_point(hit).unwrap().sub(v(1.0, 1.0, 0.0)).length() < 1e-9);
        // The foot of the perpendicular from `top` lands on the same point.
        let perp = c
            .add_solid(SolidKind::PerpLine {
                through: top,
                plane,
            })
            .unwrap();
        let foot = c
            .add_solid(SolidKind::LinePlane { line: perp, plane })
            .unwrap();
        assert!(c.solid_point(foot).unwrap().sub(v(1.0, 1.0, 0.0)).length() < 1e-9);
        // Sphere around a through b: the line a-b meets it twice.
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: a,
                through: b,
            })
            .unwrap();
        let axis = c.add_solid(SolidKind::Line { a, b }).unwrap();
        let p0 = c
            .add_solid(SolidKind::LineSphere {
                line: axis,
                sphere,
                index: 0,
            })
            .unwrap();
        let p1 = c
            .add_solid(SolidKind::LineSphere {
                line: axis,
                sphere,
                index: 1,
            })
            .unwrap();
        assert!(
            (c.solid_point(p0).unwrap().x + 4.0).abs() < 1e-9
                && (c.solid_point(p1).unwrap().x - 4.0).abs() < 1e-9
        );
        // Plane x-y cut by a plane through three other points gives a line.
        let q1 = c.add_solid_point(v(0.0, 0.0, 1.0)).unwrap();
        let q2 = c.add_solid_point(v(1.0, 0.0, 1.0)).unwrap();
        let q3 = c.add_solid_point(v(0.0, 1.0, 2.0)).unwrap();
        let tilted = c
            .add_solid(SolidKind::Plane {
                a: q1,
                b: q2,
                c: q3,
            })
            .unwrap();
        assert!(c
            .add_solid(SolidKind::PlanePlane {
                a: plane,
                b: tilted
            })
            .is_ok());
        let cut = c
            .add_solid(SolidKind::PlaneSphere { plane, sphere })
            .unwrap();
        assert!(c.solid_items(10.0).iter().any(|i| i.id == Some(cut)));
        c.validate().unwrap();
    }

    #[test]
    fn degenerate_objects_are_rejected_and_moving_updates_dependants() {
        let mut c = Construction::new();
        let a = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(v(1.0, 0.0, 0.0)).unwrap();
        let col = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        assert!(c.add_solid(SolidKind::Plane { a, b, c: col }).is_err());
        assert!(c.add_solid(SolidKind::Segment { a, b: a }).is_err());
        assert!(c.add_solid(SolidKind::Segment { a, b: 99 }).is_err());
        let mid = c.add_solid(SolidKind::Midpoint { a, b }).unwrap();
        c.move_solid_point(b, v(4.0, 2.0, 6.0)).unwrap();
        assert!(c.solid_point(mid).unwrap().sub(v(2.0, 1.0, 3.0)).length() < 1e-12);
        assert!(c.move_solid_point(mid, v(0.0, 0.0, 0.0)).is_err());
        // A cube stands on its base; deleting a corner deletes it.
        let up = c.add_solid_point(v(0.0, 1.0, 0.0)).unwrap();
        let _ = c.move_solid_point(b, v(1.0, 0.0, 0.0));
        let cube = c.add_solid(SolidKind::Cube { a, b, c: up }).unwrap();
        let faces = c
            .solid_items(10.0)
            .iter()
            .filter(|i| i.id == Some(cube) && matches!(i.kind, ItemKind::Polygon { .. }))
            .count();
        assert_eq!(faces, 6);
        let removed = c.delete_solid(up).unwrap();
        assert!(removed.contains(&cube) && !removed.contains(&a));
        c.validate().unwrap();
        // JSON round trip keeps live objects.
        let again = Construction::from_json(&c.to_json().unwrap()).unwrap();
        assert_eq!(again.solids, c.solids);
    }

    #[test]
    fn a_sphere_offers_finer_grid_layers() {
        let mut c = Construction::new();
        let centre = c.add_solid_point(v(0.0, 0.0, 0.0)).unwrap();
        let through = c.add_solid_point(v(2.0, 0.0, 0.0)).unwrap();
        let sphere = c
            .add_solid(SolidKind::Sphere {
                center: centre,
                through,
            })
            .unwrap();
        let layers: Vec<(u8, usize)> = c
            .solid_items(10.0)
            .iter()
            .filter(|i| i.id == Some(sphere))
            .filter_map(|i| match &i.kind {
                ItemKind::Polyline { runs } => Some((i.detail, runs.len())),
                _ => None,
            })
            .collect();
        // Base: 5 parallels and 5 meridian circles; each finer layer adds the circles halfway between the ones before.
        assert_eq!(layers, vec![(0, 5 + 5), (1, 6 + 5), (2, 12 + 10)]);
    }

    #[test]
    fn prisms_pyramids_and_circles() {
        let mut c = Construction::new();
        let p: Vec<_> = [v(0.0, 0.0, 0.0), v(3.0, 0.0, 0.0), v(0.0, 3.0, 0.0)]
            .into_iter()
            .map(|q| c.add_solid_point(q).unwrap())
            .collect();
        let apex = c.add_solid_point(v(1.0, 1.0, 4.0)).unwrap();
        let pyramid = c
            .add_solid(SolidKind::Pyramid {
                base: p.clone(),
                apex,
            })
            .unwrap();
        let prism = c
            .add_solid(SolidKind::Prism {
                base: p.clone(),
                top: apex,
            })
            .unwrap();
        let circle = c
            .add_solid(SolidKind::Circle {
                a: p[0],
                b: p[1],
                c: p[2],
            })
            .unwrap();
        let items = c.solid_items(10.0);
        let count = |id| items.iter().filter(|i| i.id == Some(id)).count();
        assert_eq!(count(pyramid), 5); // 4 faces + edges
        assert_eq!(count(prism), 6); // 5 faces + edges
        assert_eq!(count(circle), 1);
        assert!(c.solid_items(10.0).iter().all(|i| i.validate().is_ok()));
    }
}

#[cfg(test)]
mod formula_tests {
    use super::*;
    use crate::Parameter;

    #[test]
    fn a_formula_point_follows_its_points_and_sliders() {
        let mut c = Construction::new();
        c.set_parameter(Parameter {
            name: "t".into(),
            value: 0.25,
            min: 0.0,
            max: 1.0,
        })
        .unwrap();
        let a = c.add_solid_point(Vec3::new(0.0, 0.0, 0.0)).unwrap();
        let b = c.add_solid_point(Vec3::new(4.0, 0.0, 0.0)).unwrap();
        let d = c
            .add_solid(SolidKind::ExprPoint {
                expr: "(t * B) + ((1 - t) * A) + (0, 0, 2 * t)".into(),
                refs: vec![("A".into(), a), ("B".into(), b)],
            })
            .unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(1.0, 0.0, 0.5)));
        c.set_parameter(Parameter {
            name: "t".into(),
            value: 1.0,
            min: 0.0,
            max: 1.0,
        })
        .unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(4.0, 0.0, 2.0)));
        c.move_solid_point(b, Vec3::new(8.0, 0.0, 0.0)).unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(8.0, 0.0, 2.0)));
        // A formula naming something that does not exist is rejected, not stored.
        assert!(c
            .add_solid(SolidKind::ExprPoint {
                expr: "Q + A".into(),
                refs: vec![("A".into(), a)],
            })
            .is_err());
        c.set_solid_trace(d, true).unwrap();
        assert_eq!(c.traced_solids(), vec![d]);
    }
}

//! What several of these geometries are made with.

use crate::{Construction, GeometryObject, Vec2};
use std::cell::RefCell;
use std::rc::Rc;

pub(super) fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

pub(super) fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

/// A quarter turn to the left.
pub(super) fn left(v: Vec2) -> Vec2 {
    Vec2::new(-v.y, v.x)
}

pub(super) fn angle(v: Vec2) -> f64 {
    v.y.atan2(v.x)
}

pub(super) fn heading(angle: f64) -> Vec2 {
    let (sin, cos) = angle.sin_cos();
    Vec2::new(cos, sin)
}

/// A direction of length 1.
pub(super) fn unit(v: Vec2) -> Option<Vec2> {
    let l = v.length();
    (l > 0.0 && l.is_finite()).then(|| v * (1.0 / l))
}

/// Runs as they are drawn, with the mark of a new run between two of them.
pub(super) fn packed(runs: &[Vec<Vec2>]) -> Vec<f64> {
    let mut out = Vec::new();
    for run in runs.iter().filter(|run| run.len() > 1) {
        if !out.is_empty() {
            out.extend([f64::NAN, f64::NAN]);
        }
        out.extend(run.iter().flat_map(|p| [p.x, p.y]));
    }
    out
}

type Last<P, F> = Option<(P, Vec<GeometryObject>, Rc<F>)>;

/// The figure that was worked out last: the app asks many things of one before it changes.
pub(super) struct Kept<P, F>(RefCell<Last<P, F>>);

impl<P: Copy + PartialEq, F> Kept<P, F> {
    pub const fn new() -> Self {
        Self(RefCell::new(None))
    }

    /// The figure of `c` in this plane, made when it is not the one that is kept.
    pub fn figure(&self, plane: P, c: &Construction, make: impl FnOnce() -> F) -> Rc<F> {
        if let Some((p, objects, figure)) = &*self.0.borrow() {
            if *p == plane && *objects == c.objects {
                return figure.clone();
            }
        }
        let made = Rc::new(make());
        *self.0.borrow_mut() = Some((plane, c.objects.clone(), made.clone()));
        made
    }
}

//! A flat figure laid over a ground in space: what the 3D view shows of a geometry whose places stand above the plane.

use super::Drawn;
use crate::sconstruct::measure_number;
use crate::space::{Item, ItemKind, Vec3};
use crate::{Construction, GeometryObject, ObjectId, ObjectKind, Vec2};
use std::collections::HashMap;

/// The colour of what belongs to the geometry and not to the figure.
pub(crate) const GROUND_COLOR: &str = "#8aa0b8";

/// Something of the ground itself, this strong.
pub(crate) fn ground(mut item: Item, opacity: f64) -> Item {
    item.color = Some(GROUND_COLOR.into());
    item.opacity = opacity;
    item
}

/// An item of an object, with its name and looks.
pub(crate) fn dressed(object: &GeometryObject, mut item: Item) -> Item {
    let style = object.style.clone().unwrap_or_default();
    item.id = Some(object.id.0);
    item.color = style.color;
    item.opacity = style.opacity.unwrap_or(item.opacity);
    item
}

/// What is shown of the figure of `c`. `lay` takes each straight piece of its `curves` to space, to nothing where the picture
/// ends, and `stand` a place.
pub(crate) fn figure(
    c: &Construction,
    curves: Vec<Drawn>,
    lay: &dyn Fn(Vec2, Vec2) -> Vec<Vec3>,
    stand: &dyn Fn(Vec2) -> Option<Vec3>,
) -> Vec<Item> {
    let curves: HashMap<ObjectId, Vec<f64>> = curves.into_iter().collect();
    let positions = c.positions();
    let measured: HashMap<ObjectId, (f64, Vec2)> = c
        .measurements(1.0)
        .into_iter()
        .filter_map(|m| Some((m.id, (m.value?, m.anchor))))
        .collect();
    let (texts, live) = (c.text_positions(), c.live_texts());
    let words = |words: String, at: Vec2| {
        let position = stand(at)?;
        Some(Item {
            label: Some(words),
            kind: ItemKind::Label { position },
            ..Item::point(None, position)
        })
    };
    let mut out = Vec::new();
    for object in c.objects.iter().filter(|o| !o.hidden) {
        let item = if let Some(run) = curves.get(&object.id) {
            let places: Vec<Vec2> = run
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| Vec2::new(p[0], p[1]))
                .collect();
            let mut runs: Vec<Vec<Vec3>> = Vec::new();
            for pair in places
                .windows(2)
                .filter(|p| p.iter().all(|p| p.is_finite()))
            {
                let laid = lay(pair[0], pair[1]);
                if laid.is_empty() {
                    continue;
                }
                match runs.last_mut().filter(|run| run.last() == laid.first()) {
                    Some(run) => run.extend(&laid[1..]),
                    None => runs.push(laid),
                }
            }
            runs.retain(|run| run.len() > 1);
            (!runs.is_empty()).then(|| Item::polyline(None, runs))
        } else if let Some(at) = positions.get(&object.id) {
            let label = object.label.clone();
            let label = label.unwrap_or_else(|| format!("P{}", object.id.0));
            stand(*at).map(|place| Item::point(Some(label), place))
        } else if let (Some((value, at)), ObjectKind::Measure { quantity, .. }) =
            (measured.get(&object.id), &object.kind)
        {
            // Only the p-adic plane measures here, and a distance in it is one over a power of p.
            let value = if *value > 0.0 && *value < 1.0 {
                format!("1/{}", (1.0 / *value).round())
            } else {
                measure_number(*value)
            };
            words(format!("{} = {value}", quantity.symbol()), *at)
        } else if let (ObjectKind::Text { content, .. }, Some(at)) =
            (&object.kind, texts.get(&object.id))
        {
            let shown = live.get(&object.id).map_or(content, |text| &text.shown);
            words(shown.clone(), *at)
        } else {
            None
        };
        out.extend(item.map(|item| dressed(object, item)));
    }
    // A point stands over the lines through its place.
    out.sort_by_key(|item| item.label.is_some());
    out
}

//! 3D elements of a GeoGebra file (`point3d`, `segment3d`, `line3d`, `plane3d`, `quadric`,
//! `conic3d`). They are imported as the geometry stored in the file, not as live constructions.

use super::{attributes, Run};
use crate::Severity;
use pnm_core::space::{self, Item, ItemKind, Vec3};
use roxmltree::Node;
use std::collections::{HashMap, HashSet};

const THREE_D_TYPES: [&str; 9] = [
    "point3d",
    "segment3d",
    "line3d",
    "plane3d",
    "quadric",
    "conic3d",
    "vector3d",
    "polygon3d",
    "surfacecartesian3d",
];

fn child<'a>(node: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    node.children()
        .find(|n| n.is_element() && n.tag_name().name() == name)
}

fn num(node: Node, name: &str) -> Option<f64> {
    node.attribute(name)?.parse().ok()
}

fn hex_color(node: Node) -> Option<String> {
    let c = child(node, "objColor")?;
    let channel = |n: &str| c.attribute(n)?.parse::<u8>().ok();
    let (r, g, b) = (channel("r")?, channel("g")?, channel("b")?);
    // Near-black ink would vanish on the dark 3D canvas as it does in 2D; leave it to the theme.
    (u16::from(r) + u16::from(g) + u16::from(b) > 120).then(|| format!("#{r:02x}{g:02x}{b:02x}"))
}

fn alpha(node: Node) -> Option<f64> {
    num(child(node, "objColor")?, "alpha").filter(|a| (0.0..=1.0).contains(a))
}

fn coords3(node: Node) -> Option<Vec3> {
    let c = child(node, "coords")?;
    let w = num(c, "w").unwrap_or(1.0);
    (w.abs() > 1e-12).then_some(())?;
    Some(Vec3::new(
        num(c, "x")? / w,
        num(c, "y")? / w,
        num(c, "z")? / w,
    ))
}

impl Run<'_> {
    /// Imports every 3D element into `construction.space` and returns the labels it handled, so the
    /// 2D pass leaves them alone.
    pub(super) fn import_space(
        &mut self,
        construction: Node,
        elements: &HashMap<&str, Node>,
    ) -> HashSet<String> {
        let mut handled = HashSet::new();
        let kinds = |label: &str| elements.get(label).and_then(|n| n.attribute("type"));
        if !elements.values().any(|n| {
            n.attribute("type")
                .is_some_and(|t| THREE_D_TYPES.contains(&t))
        }) {
            return handled;
        }
        // Commands by output label.
        let mut commands: HashMap<String, (String, Vec<String>)> = HashMap::new();
        // A cylinder or a cone is one object here; GeoGebra also has its circles and its side, as further outputs.
        let mut parts: HashMap<String, String> = HashMap::new();
        for node in construction
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "command")
        {
            let name = node.attribute("name").unwrap_or("").to_string();
            let inputs = attributes(node, "input");
            let outputs = attributes(node, "output");
            if matches!(name.as_str(), "Cylinder" | "Cone") && outputs.len() > 1 {
                let solid = &outputs[0];
                parts.extend(outputs.iter().map(|part| (part.clone(), solid.clone())));
            }
            for out in outputs {
                commands.insert(out, (name.clone(), inputs.clone()));
            }
        }
        let mut points: HashMap<String, Vec3> = HashMap::new();
        for (label, node) in elements {
            if node.attribute("type") == Some("point3d") {
                if let Some(p) = coords3(*node) {
                    points.insert((*label).to_string(), p);
                }
            }
        }
        let reach = points.values().map(|p| p.length()).fold(4.0f64, f64::max) * 1.6;
        let mut planes: HashMap<String, (Vec3, f64)> = HashMap::new();
        let mut quadrics: HashMap<String, [f64; 10]> = HashMap::new();
        let mut lines: HashMap<String, (Vec3, Vec3)> = HashMap::new();

        // Points defined by formulas (or Rotate) stay live: they follow their points and sliders.
        let live = elements.iter().any(|(label, n)| {
            n.attribute("type") == Some("point3d")
                && (self.expressions.contains_key(*label)
                    || matches!(commands.get(*label), Some((name, _)) if name == "Rotate"))
        }) || !parts.is_empty();
        let mut solid_ids: HashMap<String, u32> = HashMap::new();
        if live {
            // Sliders first: a formula needs their values to be accepted.
            for node in construction
                .children()
                .filter(|n| n.is_element() && n.tag_name().name() == "element")
            {
                let Some(label) = node.attribute("label") else {
                    continue;
                };
                if node.attribute("type") == Some("numeric")
                    && !commands.contains_key(label)
                    && self.import_parameter(node, label)
                {
                    handled.insert(label.to_string());
                }
            }
        }

        // Document order, so a command's inputs are known before it is used.
        for node in construction
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "element")
        {
            let (Some(label), Some(kind)) = (node.attribute("label"), node.attribute("type"))
            else {
                continue;
            };
            let part = parts.get(label);
            if !THREE_D_TYPES.contains(&kind) && part.is_none() {
                continue;
            }
            handled.insert(label.to_string());
            if let Some(solid) = part {
                if solid != label {
                    continue;
                }
                let (name, inputs) = &commands[label];
                let made = (|| {
                    let [base, top, radius] = inputs.as_slice() else {
                        return Err(format!(
                            "{name} on a circle is not supported; one from two centres and a radius is"
                        ));
                    };
                    let point = |name: &String| {
                        solid_ids
                            .get(name)
                            .copied()
                            .ok_or_else(|| format!("{name} is not a 3D point that was imported"))
                    };
                    let (base, top) = (point(base)?, point(top)?);
                    let text = self.expressions.get(radius).unwrap_or(radius);
                    let fixed = radius_of(text, &points, elements);
                    let slider = self.construction.parameters.iter().any(|p| p.name == *text);
                    let by = (slider || fixed.is_none()).then(|| text.clone());
                    let flat = if name == "Cone" { None } else { by.clone() };
                    let radius = fixed.unwrap_or(1.0);
                    if by.is_none() && text.parse::<f64>().is_err() {
                        self.note(
                            Severity::Warning,
                            Some(label),
                            "its radius is a length of the figure; it keeps its present size",
                        );
                    }
                    self.construction
                        .add_solid(pnm_core::solid::SolidKind::Frustum {
                            base,
                            top,
                            radius,
                            by,
                            top_radius: if name == "Cone" { 0.0 } else { radius },
                            top_by: flat,
                        })
                        .map_err(|e| e.to_string())
                })();
                match made {
                    Ok(id) => {
                        let _ = self
                            .construction
                            .set_solid_label(id, Some(label.to_string()));
                        let hidden = child(node, "show")
                            .is_some_and(|s| s.attribute("object") == Some("false"));
                        let _ = self.construction.set_solid_hidden(id, hidden);
                        self.total += 1;
                        self.imported += 1;
                    }
                    Err(reason) => {
                        let mut all: Vec<String> = parts
                            .iter()
                            .filter(|(_, of)| *of == solid)
                            .map(|(part, _)| part.clone())
                            .collect();
                        all.sort();
                        self.skip(node, &all, None, reason);
                    }
                }
                continue;
            }
            if live && kind == "point3d" {
                let expression = match (self.expressions.get(label), commands.get(label)) {
                    (Some(exp), _) => Some(exp.clone()),
                    (None, Some((name, inputs))) if name == "Rotate" && inputs.len() == 3 => Some(
                        format!("Rotate({}, {}, {})", inputs[0], inputs[1], inputs[2]),
                    ),
                    _ => None,
                };
                let made = match expression {
                    Some(exp) => pnm_core::vecexpr::Expression::parse(&exp)
                        .map_err(|e| format!("formula not understood: {e}"))
                        .and_then(|parsed| {
                            let refs = parsed
                                .names()
                                .into_iter()
                                .filter_map(|n| solid_ids.get(&n).map(|id| (n, *id)))
                                .collect();
                            self.construction
                                .add_solid(pnm_core::solid::SolidKind::ExprPoint {
                                    expr: exp,
                                    refs,
                                })
                                .map_err(|e| e.to_string())
                        }),
                    None => coords3(node)
                        .ok_or_else(|| "point at infinity or without coordinates".to_string())
                        .and_then(|p| {
                            self.construction
                                .add_solid_point(p)
                                .map_err(|e| e.to_string())
                        }),
                };
                match made {
                    Ok(id) => {
                        solid_ids.insert(label.to_string(), id);
                        let _ = self
                            .construction
                            .set_solid_label(id, Some(label.to_string()));
                        let hidden = child(node, "show")
                            .is_some_and(|s| s.attribute("object") == Some("false"));
                        let _ = self.construction.set_solid_hidden(id, hidden);
                        if child(node, "trace").is_some_and(|t| t.attribute("val") == Some("true"))
                        {
                            let _ = self.construction.set_solid_trace(id, true);
                        }
                        self.total += 1;
                        self.imported += 1;
                    }
                    Err(reason) => self.skip(node, &[label.to_string()], None, reason),
                }
                continue;
            }
            let mut item = None;
            let result: Result<Item, String> = (|| match kind {
                "point3d" => points
                    .get(label)
                    .map(|p| Item::point(Some(label.into()), *p))
                    .ok_or_else(|| "point at infinity or without coordinates".to_string()),
                "segment3d" => {
                    let (name, inputs) = commands
                        .get(label)
                        .ok_or("segment without its defining command")?;
                    if name != "Segment" || inputs.len() != 2 {
                        return Err(format!("3D segment made by {name} is not supported"));
                    }
                    let a = *points
                        .get(&inputs[0])
                        .ok_or("segment end point is not a 3D point")?;
                    let b = *points
                        .get(&inputs[1])
                        .ok_or("segment end point is not a 3D point")?;
                    Ok(Item::polyline(Some(label.into()), vec![vec![a, b]]))
                }
                "line3d" => {
                    let c = child(node, "coords").ok_or("line without coordinates")?;
                    let origin = Vec3::new(
                        num(c, "ox").ok_or("bad line")?,
                        num(c, "oy").ok_or("bad line")?,
                        num(c, "oz").ok_or("bad line")?,
                    );
                    let dir = Vec3::new(
                        num(c, "vx").ok_or("bad line")?,
                        num(c, "vy").ok_or("bad line")?,
                        num(c, "vz").ok_or("bad line")?,
                    );
                    lines.insert(label.to_string(), (origin, dir));
                    let run =
                        space::line_run(origin, dir, reach).ok_or("line with zero direction")?;
                    Ok(Item::polyline(Some(label.into()), vec![run]))
                }
                "plane3d" => {
                    let c = child(node, "coords").ok_or("plane without coordinates")?;
                    let normal = Vec3::new(
                        num(c, "x").ok_or("bad plane")?,
                        num(c, "y").ok_or("bad plane")?,
                        num(c, "z").ok_or("bad plane")?,
                    );
                    let offset = num(c, "w").ok_or("bad plane")?;
                    planes.insert(label.to_string(), (normal, offset));
                    let ring =
                        space::plane_ring(normal, offset, reach).ok_or("plane with zero normal")?;
                    let mut item = Item::point(Some(label.into()), Vec3::new(0.0, 0.0, 0.0));
                    item.kind = ItemKind::Polygon { ring };
                    item.opacity = alpha(node).filter(|a| *a > 0.0).unwrap_or(0.18);
                    Ok(item)
                }
                "quadric" => {
                    let m = child(node, "matrix").ok_or("quadric without matrix")?;
                    let mut a = [0.0; 10];
                    for (i, slot) in a.iter_mut().enumerate() {
                        *slot = num(m, &format!("A{i}")).ok_or("bad quadric matrix")?;
                    }
                    quadrics.insert(label.to_string(), a);
                    let mut item = Item::polyline(Some(label.into()), vec![]);
                    item.kind = ItemKind::Polyline {
                        runs: space::quadric_wireframe(&a, reach),
                    };
                    item.opacity = 0.45;
                    Ok(item)
                }
                "conic3d" => {
                    let (name, inputs) = commands
                        .get(label)
                        .ok_or("conic without its defining command")?;
                    match (name.as_str(), inputs.len()) {
                        ("Circle", 3) => {
                            let center = *points
                                .get(&inputs[0])
                                .ok_or("circle centre is not a 3D point")?;
                            let radius = radius_of(&inputs[1], &points, elements)
                                .ok_or("circle radius is not a known length")?;
                            let axis = lines
                                .get(&inputs[2])
                                .map(|l| l.1)
                                .ok_or("circle axis is not a 3D line")?;
                            let run = space::circle_run(center, axis, radius, 96)
                                .ok_or("degenerate circle")?;
                            Ok(Item::polyline(Some(label.into()), vec![run]))
                        }
                        ("IntersectPath" | "Intersect" | "Intersection", 2) => {
                            let (n, d) = planes
                                .get(&inputs[0])
                                .ok_or("section needs a plane first")?;
                            let q = quadrics
                                .get(&inputs[1])
                                .ok_or("section needs a quadric second")?;
                            let runs = space::plane_quadric_section(*n, *d, q, reach);
                            if runs.is_empty() {
                                Err("the plane does not meet the quadric in the viewed region"
                                    .into())
                            } else {
                                Ok(Item::polyline(Some(label.into()), runs))
                            }
                        }
                        _ => Err(format!("3D conic made by {name} is not supported")),
                    }
                }
                other => Err(format!("{other} is not supported")),
            })();
            match result {
                Ok(mut done) => {
                    done.color = hex_color(node);
                    done.hidden =
                        child(node, "show").is_some_and(|s| s.attribute("object") == Some("false"));
                    if done.hidden {
                        self.note(
                            Severity::Info,
                            Some(label),
                            "hidden in the source; imported hidden",
                        );
                    }
                    item = Some(done);
                }
                Err(reason) => self.skip(node, &[label.to_string()], None, reason),
            }
            if let Some(done) = item {
                match self.construction.space.push(done) {
                    Ok(()) => {
                        self.total += 1;
                        self.imported += 1;
                    }
                    Err(error) => self.skip(node, &[label.to_string()], None, error.to_string()),
                }
            }
        }
        // Commands whose outputs are all handled 3D elements belong to the 3D pass too.
        let _ = kinds;
        if live {
            self.note(
                Severity::Info,
                None,
                "3D points, cylinders and cones are live: they follow their points and sliders",
            );
        }
        if !handled.is_empty() && !live {
            self.note(
                Severity::Info,
                None,
                "3D objects are imported as the geometry stored in the file (static, not live constructions); use the 3D view to see them",
            );
        }
        handled
    }
}

/// `Segment[A, B]`, a segment's label-free spelling, or a number.
fn radius_of(
    text: &str,
    points: &HashMap<String, Vec3>,
    elements: &HashMap<&str, Node>,
) -> Option<f64> {
    if let Ok(v) = text.trim().parse::<f64>() {
        return Some(v);
    }
    if let Some((name, args)) = super::split_inline(text) {
        if name == "Segment" && args.len() == 2 {
            return Some(points.get(&args[0])?.sub(*points.get(&args[1])?).length());
        }
    }
    let value = child(*elements.get(text)?, "value")?;
    num(value, "val")
}

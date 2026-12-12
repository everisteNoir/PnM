//! Writes a construction as GeoGebra's `geogebra.xml`, the document inside a `.ggb` archive.
//!
//! Only objects that GeoGebra has a command for are written. Anything else (and every constraint,
//! timeline step and 3D object) is listed in [`GgbExport::skipped`]; nothing is dropped silently.
//! Objects that depend on a skipped object are skipped as well, because GeoGebra could not
//! rebuild them.

use pnm_core::{Construction, GeometryObject, ObjectId, ObjectKind};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The document and what could not be written.
#[derive(Debug, Clone, PartialEq)]
pub struct GgbExport {
    pub xml: String,
    pub skipped: Vec<String>,
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// One command (or free element) to write, before its labels are known.
struct Step {
    command: Option<(&'static str, Vec<String>)>,
    /// The element type GeoGebra stores the result under.
    element: &'static str,
    /// Extra children of the element (coordinates, expressions...).
    body: String,
}

pub fn export_geogebra(construction: &Construction) -> GgbExport {
    let mut skipped: Vec<String> = Vec::new();
    let mut names: BTreeMap<ObjectId, String> = BTreeMap::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut body = String::new();
    let mut counter = 0usize;
    let mut written_tangents: BTreeSet<(ObjectId, ObjectId)> = BTreeSet::new();

    let mut name_for = |object: &GeometryObject, taken: &mut BTreeSet<String>| -> String {
        let wanted = object.label.clone().filter(|l| {
            l.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        let base = wanted.unwrap_or_else(|| {
            if object.kind.is_point() {
                format!("P{}", object.id.0)
            } else {
                format!("o{}", object.id.0)
            }
        });
        let mut name = base.clone();
        while !taken.insert(name.clone()) {
            counter += 1;
            name = format!("{base}_{counter}");
        }
        name
    };

    for object in construction.objects() {
        let id = object.id;
        if names.contains_key(&id) {
            continue; // the second tangent of a pair already written
        }
        // Everything an object is built from must have been written.
        let missing = object
            .kind
            .dependencies()
            .into_iter()
            .find(|dep| !names.contains_key(dep));
        let label_of = |dep: &ObjectId| names.get(dep).cloned().unwrap_or_default();
        let ins = |ids: &[ObjectId]| -> Vec<String> { ids.iter().map(&label_of).collect() };
        let tag = format!("object {}", id.0);
        if let Some(dep) = missing {
            skipped.push(format!(
                "{tag}: depends on object {} which could not be written",
                dep.0
            ));
            continue;
        }
        let here = construction.point_position(id);
        let step: Option<Step> = match &object.kind {
            ObjectKind::Point { position } => Some(Step {
                command: None,
                element: "point",
                body: format!(
                    "<coords x=\"{}\" y=\"{}\" z=\"1\"/>",
                    position.x, position.y
                ),
            }),
            ObjectKind::Line { start, end } => Some(cmd("Line", ins(&[*start, *end]), "line")),
            ObjectKind::Segment { start, end } => {
                if object.style.as_ref().is_some_and(|s| s.arrow) {
                    Some(cmd("Vector", ins(&[*start, *end]), "vector"))
                } else {
                    Some(cmd("Segment", ins(&[*start, *end]), "segment"))
                }
            }
            ObjectKind::Ray { start, through } => Some(cmd("Ray", ins(&[*start, *through]), "ray")),
            ObjectKind::Circle { center, through } => {
                Some(cmd("Circle", ins(&[*center, *through]), "conic"))
            }
            ObjectKind::Midpoint { a, b } => Some(cmd("Midpoint", ins(&[*a, *b]), "point")),
            ObjectKind::Center { of } => Some(cmd("Center", ins(&[*of]), "point")),
            ObjectKind::Perpendicular { through, reference } => Some(cmd(
                "PerpendicularLine",
                ins(&[*through, *reference]),
                "line",
            )),
            ObjectKind::Parallel { through, reference } => {
                Some(cmd("Line", ins(&[*through, *reference]), "line"))
            }
            ObjectKind::Intersection {
                first,
                second,
                index,
            } => {
                let mut inputs = ins(&[*first, *second]);
                inputs.push((u32::from(*index) + 1).to_string());
                Some(cmd("Intersect", inputs, "point"))
            }
            ObjectKind::PerpendicularBisector { a, b } => {
                Some(cmd("PerpendicularBisector", ins(&[*a, *b]), "line"))
            }
            ObjectKind::AngleBisector { a, vertex, b } => {
                Some(cmd("AngleBisector", ins(&[*a, *vertex, *b]), "line"))
            }
            ObjectKind::CircleThroughThree { a, b, c } => {
                Some(cmd("Circle", ins(&[*a, *b, *c]), "conic"))
            }
            ObjectKind::PointOn { curve, .. } => {
                let mut step = cmd("Point", ins(&[*curve]), "point");
                if let Some(at) = here {
                    step.body = format!("<coords x=\"{}\" y=\"{}\" z=\"1\"/>", at.x, at.y);
                }
                Some(step)
            }
            ObjectKind::Arc { center, start, end } => {
                Some(cmd("CircleArc", ins(&[*center, *start, *end]), "conicpart"))
            }
            ObjectKind::Sector { center, start, end } => Some(cmd(
                "CircleSector",
                ins(&[*center, *start, *end]),
                "conicpart",
            )),
            ObjectKind::Semicircle { a, b } => Some(cmd("Semicircle", ins(&[*a, *b]), "conicpart")),
            ObjectKind::Ellipse { f1, f2, through } => {
                Some(cmd("Ellipse", ins(&[*f1, *f2, *through]), "conic"))
            }
            ObjectKind::Hyperbola { f1, f2, through } => {
                Some(cmd("Hyperbola", ins(&[*f1, *f2, *through]), "conic"))
            }
            ObjectKind::Parabola { focus, directrix } => {
                Some(cmd("Parabola", ins(&[*focus, *directrix]), "conic"))
            }
            ObjectKind::ConicFive { points } => Some(cmd("Conic", ins(points), "conic")),
            ObjectKind::CircleRadius { center, radius } => {
                let mut inputs = ins(&[*center]);
                inputs.push(radius.to_string());
                Some(cmd("Circle", inputs, "conic"))
            }
            ObjectKind::Angle { a, vertex, b } => {
                Some(cmd("Angle", ins(&[*a, *vertex, *b]), "angle"))
            }
            ObjectKind::LineAngle { first, second } => {
                Some(cmd("Angle", ins(&[*first, *second]), "angle"))
            }
            ObjectKind::Locus { tracer, mover } => {
                Some(cmd("Locus", ins(&[*tracer, *mover]), "locus"))
            }
            ObjectKind::Envelope { path, mover } => {
                Some(cmd("Envelope", ins(&[*path, *mover]), "locus"))
            }
            ObjectKind::Polygon { vertices } => Some(cmd("Polygon", ins(vertices), "polygon")),
            ObjectKind::Reflect { point, mirror } => {
                Some(cmd("Reflect", ins(&[*point, *mirror]), "point"))
            }
            ObjectKind::Rotate {
                point,
                center,
                degrees,
            } => {
                let mut inputs = ins(&[*point]);
                inputs.push(format!("{degrees}°"));
                inputs.push(label_of(center));
                Some(cmd("Rotate", inputs, "point"))
            }
            ObjectKind::Dilate {
                point,
                center,
                factor,
            } => {
                let mut inputs = ins(&[*point]);
                inputs.push(factor.to_string());
                inputs.push(label_of(center));
                Some(cmd("Dilate", inputs, "point"))
            }
            ObjectKind::Function { .. } | ObjectKind::Implicit { .. } => None,
            ObjectKind::Tangent { point, circle, .. } => {
                // One `Tangent` command yields both lines; write it once for the pair.
                if !written_tangents.insert((*point, *circle)) {
                    None
                } else {
                    let mut inputs = ins(&[*point, *circle]);
                    inputs.truncate(2);
                    let mut step = cmd("Tangent", inputs, "line");
                    step.element = "line";
                    Some(step)
                }
            }
            ObjectKind::TangentAt { .. }
            | ObjectKind::Offset { .. }
            | ObjectKind::LimitingParallel { .. }
            | ObjectKind::CommonPerpendicular { .. }
            | ObjectKind::Antipode { .. }
            | ObjectKind::Pole { .. }
            | ObjectKind::Polar { .. }
            | ObjectKind::PointAtInfinity { .. }
            | ObjectKind::ConicPolar { .. }
            | ObjectKind::ConicPole { .. }
            | ObjectKind::HarmonicConjugate { .. }
            | ObjectKind::ProjectiveImage { .. }
            | ObjectKind::CircleCompass { .. }
            | ObjectKind::ConicMatrix { .. }
            | ObjectKind::Translate { .. }
            | ObjectKind::Measure { .. } => {
                skipped.push(format!(
                    "{tag}: this kind of object has no GeoGebra command here"
                ));
                continue;
            }
        };

        let name = name_for(object, &mut taken);
        names.insert(id, name.clone());

        if let ObjectKind::Function { expression } = &object.kind {
            let _ = write!(
                body,
                "<expression label=\"{n}\" exp=\"{n}(x) = {e}\"/>\n<element type=\"function\" label=\"{n}\">{extras}</element>\n",
                n = escape(&name),
                e = escape(expression),
                extras = extras(object)
            );
            continue;
        }
        if let ObjectKind::Implicit { expression } = &object.kind {
            let _ = write!(
                body,
                "<expression label=\"{n}\" exp=\"{e}\"/>
<element type=\"implicitpoly\" label=\"{n}\">{extras}</element>
",
                n = escape(&name),
                e = escape(expression),
                extras = extras(object)
            );
            continue;
        }
        let Some(step) = step else {
            // The second tangent of an already written pair: its label is the command's second output.
            continue;
        };
        let mut outputs = vec![name.clone()];
        if let ObjectKind::Tangent { point, circle, .. } = &object.kind {
            // Both tangent lines come from the one command; the other one gets its own object's name.
            let others: Vec<&GeometryObject> = construction
                .objects()
                .iter()
                .filter(|o| {
                    o.id != id
                        && matches!(&o.kind, ObjectKind::Tangent { point: p, circle: c, .. } if p == point && c == circle)
                })
                .collect();
            for other in others {
                let other_name = name_for(other, &mut taken);
                names.insert(other.id, other_name.clone());
                outputs.push(other_name);
            }
        }
        if let Some((command, inputs)) = &step.command {
            let _ = write!(body, "<command name=\"{command}\"><input");
            for (i, input) in inputs.iter().enumerate() {
                let _ = write!(body, " a{i}=\"{}\"", escape(input));
            }
            let _ = write!(body, "/><output");
            for (i, output) in outputs.iter().enumerate() {
                let _ = write!(body, " a{i}=\"{}\"", escape(output));
            }
            body.push_str("/></command>\n");
        }
        for (k, output) in outputs.iter().enumerate() {
            let element = if k == 0 { step.element } else { "line" };
            let own = if k == 0 {
                object
            } else {
                construction
                    .objects()
                    .iter()
                    .find(|o| names.get(&o.id) == Some(output))
                    .unwrap_or(object)
            };
            let _ = writeln!(
                body,
                "<element type=\"{element}\" label=\"{}\">{}{}</element>\n",
                escape(output),
                extras(own),
                if k == 0 { step.body.as_str() } else { "" },
            );
        }
    }

    if !construction.constraints.is_empty() {
        skipped.push(format!(
            "{} constraint(s): GeoGebra has no equivalent",
            construction.constraints.len()
        ));
    }

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<geogebra format=\"5.0\" version=\"5.0.0.0\" app=\"classic\" platform=\"w\">\n<euclidianView>\n<viewNumber viewNo=\"1\"/>\n<coordSystem xZero=\"215\" yZero=\"315\" scale=\"50\" yscale=\"50\"/>\n</euclidianView>\n<construction title=\"",
    );
    xml.push_str(&escape(
        construction.metadata.title.as_deref().unwrap_or(""),
    ));
    xml.push_str("\" author=\"\" date=\"\">\n");
    xml.push_str(&body);
    xml.push_str("</construction>\n</geogebra>\n");
    GgbExport { xml, skipped }
}

fn cmd(command: &'static str, inputs: Vec<String>, element: &'static str) -> Step {
    Step {
        command: Some((command, inputs)),
        element,
        body: String::new(),
    }
}

/// Visibility, colour and layer of an object, as GeoGebra element children.
fn extras(object: &GeometryObject) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "<show object=\"{}\" label=\"{}\"/>",
        !object.hidden,
        object.kind.is_point()
    );
    if let Some(color) = object.style.as_ref().and_then(|s| s.color.as_deref()) {
        let hex = color.trim_start_matches('#');
        if hex.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            ) {
                let _ = write!(out, "<objColor r=\"{r}\" g=\"{g}\" b=\"{b}\" alpha=\"0\"/>");
            }
        }
    }
    if object.layer > 0 {
        let _ = write!(out, "<layer val=\"{}\"/>", object.layer);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pnm_core::Vec2;

    #[test]
    fn a_construction_survives_a_round_trip_through_geogebra_xml() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let d = c.add_point(Vec2::new(0.0, 3.0)).unwrap();
        let circle = c.add_circle(a, b).unwrap();
        let line = c.add_line(b, d).unwrap();
        let hit = c.add_intersection(circle, line, 0).unwrap();
        let m = c.add_midpoint(a, d).unwrap();
        c.add_segment(m, hit).unwrap();
        c.set_layer(circle, 3).unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        assert_eq!(back.construction.objects().len(), c.objects().len());
        assert!(back.construction.objects().iter().any(|o| o.layer == 3));
    }

    #[test]
    fn unsupported_objects_and_constraints_are_listed() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(1.0, 0.0)).unwrap();
        c.add_constraint(pnm_core::Constraint::Horizontal { a, b })
            .unwrap();
        let exported = export_geogebra(&c);
        assert_eq!(exported.skipped.len(), 1);
    }

    #[test]
    fn measurements_are_reported_as_skipped_not_dropped_silently() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.0, 4.0)).unwrap();
        c.add_measure(pnm_core::measure::Quantity::Distance, vec![a, b])
            .unwrap();
        let exported = export_geogebra(&c);
        assert_eq!(exported.skipped.len(), 1, "{:?}", exported.skipped);
        assert!(exported.skipped[0].contains("no GeoGebra command"));
    }
}

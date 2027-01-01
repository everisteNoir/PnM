//! Writes a construction as GeoGebra's `geogebra.xml`, the document inside a `.ggb` archive.
//!
//! Only objects that GeoGebra has a command for are written. Anything else (and every constraint,
//! timeline step and 3D object) is listed in [`GgbExport::skipped`]; nothing is dropped silently.
//! Objects that depend on a skipped object are skipped as well, because GeoGebra could not
//! rebuild them.

use pnm_core::euclid::CentreKind;
use pnm_core::measure::Quantity;
use pnm_core::tex::{has_formulas, plain_text, whole};
use pnm_core::{Construction, GeometryObject, Meeting, ObjectId, ObjectKind};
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

    for (k, slider) in construction.parameters.iter().enumerate() {
        taken.insert(slider.name.clone());
        // Without a step GeoGebra chooses one itself.
        let step = (slider.step).map_or(String::new(), |step| {
            format!("<animation step=\"{step}\" speed=\"1\" type=\"0\" playing=\"false\"/>")
        });
        let _ = writeln!(
            body,
            "<element type=\"numeric\" label=\"{}\"><value val=\"{}\"/><show object=\"true\" label=\"true\"/><labelMode val=\"1\"/><slider min=\"{}\" max=\"{}\" absoluteScreenLocation=\"true\" width=\"200\" x=\"20\" y=\"{}\" fixed=\"true\" horizontal=\"true\" showAlgebra=\"true\"/>{step}</element>",
            escape(&slider.name),
            slider.value,
            slider.min,
            slider.max,
            40 + 40 * k,
        );
    }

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
        if (object.style.as_ref()).is_some_and(|s| s.ticks > 0 && s.parallel > 0) {
            skipped.push(format!(
                "{tag}: written with its ticks, without its arrows for parallel lines: GeoGebra has one kind of mark on a segment"
            ));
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
            ObjectKind::PointAt { refs, .. } => {
                let Some(at) = here else {
                    skipped.push(format!(
                        "{tag}: its coordinates are not defined now, so it has no place to write"
                    ));
                    continue;
                };
                if !refs.is_empty() {
                    skipped.push(format!(
                        "{tag}: written where it is now; it does not follow the objects its coordinates name"
                    ));
                }
                Some(Step {
                    command: None,
                    element: "point",
                    body: format!("<coords x=\"{}\" y=\"{}\" z=\"1\"/>", at.x, at.y),
                })
            }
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
                ..
            } => {
                let kinds = [first, second].map(|id| construction.get(*id).map(|o| &o.kind));
                let graph =
                    |k: &Option<&ObjectKind>| matches!(k, Some(ObjectKind::Function { .. }));
                let equation =
                    |k: &Option<&ObjectKind>| matches!(k, Some(ObjectKind::Implicit { .. }));
                let which = match construction.graph_meeting(id) {
                    Some(Meeting::Numbered(k)) => k.to_string(),
                    // Found from the point where it is now, which a line has in GeoGebra but an equation has not.
                    Some(Meeting::Near(at)) if !kinds.iter().any(equation) => {
                        format!("({}, {})", at.x, at.y)
                    }
                    None if !kinds.iter().any(graph) => (u32::from(*index) + 1).to_string(),
                    near => {
                        skipped.push(format!(
                            "{tag}: {}",
                            if near.is_some() {
                                "GeoGebra does not find where this graph meets an equation"
                            } else {
                                "the graph meets nothing there now, so there is no place to write"
                            }
                        ));
                        continue;
                    }
                };
                let mut inputs = ins(&[*first, *second]);
                inputs.push(which);
                let mut step = cmd("Intersect", inputs, "point");
                if let Some(at) = here.filter(|_| kinds.iter().any(graph)) {
                    step.body = format!("<coords x=\"{}\" y=\"{}\" z=\"1\"/>", at.x, at.y);
                }
                Some(step)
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
            ObjectKind::Angle {
                a,
                vertex,
                b,
                inner,
            } => {
                // `Angle(A, B, C)` opens anticlockwise from A, so the sides of an inner angle go in the order in which it is one.
                let at = |id: &ObjectId| construction.point_position(*id);
                let clockwise = (at(a).zip(at(vertex)).zip(at(b))).is_some_and(|((a, v), b)| {
                    (a.x - v.x) * (b.y - v.y) < (a.y - v.y) * (b.x - v.x)
                });
                let (from, to) = if *inner && clockwise { (b, a) } else { (a, b) };
                let mut step = cmd("Angle", ins(&[*from, *vertex, *to]), "angle");
                if *inner {
                    step.body = "<allowReflexAngle val=\"false\"/>".into();
                }
                Some(step)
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
                by,
            } => {
                let mut inputs = ins(&[*point]);
                let now = construction.scale_factor(*factor, by.as_deref());
                inputs.push(now.unwrap_or(*factor).to_string());
                if let Some(by) = by {
                    skipped.push(format!(
                        "{tag}: written with the factor it has now, not with the formula {by}"
                    ));
                }
                inputs.push(label_of(center));
                Some(cmd("Dilate", inputs, "point"))
            }
            ObjectKind::Implicit { .. } if construction.is_inequality(id) => {
                skipped.push(format!("{tag}: inequalities are not written"));
                continue;
            }
            ObjectKind::Implicit { refs, .. } if !refs.is_empty() => {
                if construction.equation_with_values(id).is_none() {
                    skipped.push(format!(
                        "{tag}: something its equation names is not defined now, so it has no numbers to write"
                    ));
                    continue;
                }
                skipped.push(format!(
                    "{tag}: written with the values its equation has now; it does not follow the points it names"
                ));
                None
            }
            ObjectKind::Function { .. } | ObjectKind::Implicit { .. } => None,
            // A reflection in a circle is the inversion.
            ObjectKind::Inversion { point, circle } => {
                Some(cmd("Reflect", ins(&[*point, *circle]), "point"))
            }
            ObjectKind::TriangleCentre { a, b, c, centre } => {
                let mut inputs = ins(&[*a, *b, *c]);
                // Numbering of the Encyclopedia of Triangle Centers, which `TriangleCenter` follows.
                inputs.push(
                    match centre {
                        CentreKind::Incentre => "1",
                        CentreKind::Centroid => "2",
                        CentreKind::Circumcentre => "3",
                        CentreKind::Orthocentre => "4",
                    }
                    .to_string(),
                );
                Some(cmd("TriangleCenter", inputs, "point"))
            }
            ObjectKind::ConicPolar { point, conic } => {
                Some(cmd("Polar", ins(&[*point, *conic]), "line"))
            }
            ObjectKind::Translate { point, from, to } => {
                // `Translate` takes a vector, so one is written for it, hidden.
                let vector = fresh_name(&format!("v{}", id.0), &mut taken);
                body.push_str(&hidden_helper(
                    "Vector",
                    &ins(&[*from, *to]),
                    &vector,
                    "vector",
                ));
                let mut inputs = ins(&[*point]);
                inputs.push(vector);
                Some(cmd("Translate", inputs, "point"))
            }
            ObjectKind::CircleCompass { center, a, b } => {
                // `Circle(centre, segment)` keeps the radius equal to the segment's length.
                let side = fresh_name(&format!("s{}", id.0), &mut taken);
                body.push_str(&hidden_helper("Segment", &ins(&[*a, *b]), &side, "segment"));
                let mut inputs = ins(&[*center]);
                inputs.push(side);
                Some(cmd("Circle", inputs, "conic"))
            }
            ObjectKind::TangentAt { point } => {
                // The tangent at a point on a curve is `Tangent(point, curve)`.
                match construction.get(*point).map(|o| &o.kind) {
                    Some(ObjectKind::PointOn { curve, .. }) if names.contains_key(curve) => {
                        Some(cmd("Tangent", ins(&[*point, *curve]), "line"))
                    }
                    _ => {
                        skipped.push(format!(
                            "{tag}: the tangent is written only at a point made on its curve"
                        ));
                        continue;
                    }
                }
            }
            ObjectKind::Offset {
                from,
                length,
                degrees,
            } => {
                let (sin, cos) = degrees.to_radians().sin_cos();
                let name = name_for(object, &mut taken);
                let exp = format!("{} + ({}, {})", label_of(from), length * cos, length * sin);
                let _ = writeln!(
                    body,
                    "<expression label=\"{n}\" exp=\"{}\"/>\n<element type=\"point\" label=\"{n}\">{}</element>",
                    escape(&exp),
                    extras(object),
                    n = escape(&name),
                );
                names.insert(id, name);
                continue;
            }
            ObjectKind::Measure { quantity, targets } => {
                let command = match quantity {
                    Quantity::Distance => "Distance",
                    Quantity::Length => "Length",
                    Quantity::Perimeter => "Perimeter",
                    Quantity::Area => "Area",
                    Quantity::Radius => "Radius",
                    Quantity::Slope => "Slope",
                    Quantity::CrossRatio => "CrossRatio",
                    Quantity::Dot => "Dot",
                    Quantity::ParallelAngle => {
                        skipped.push(format!("{tag}: GeoGebra has no angle of parallelism"));
                        continue;
                    }
                    Quantity::Turn => {
                        skipped.push(format!("{tag}: GeoGebra carries no arrow round"));
                        continue;
                    }
                    Quantity::Corner => {
                        skipped.push(format!("{tag}: GeoGebra has no crease patterns"));
                        continue;
                    }
                    Quantity::Ratio => {
                        skipped.push(format!("{tag}: GeoGebra counts an affine ratio otherwise"));
                        continue;
                    }
                    Quantity::Redshift => {
                        skipped.push(format!("{tag}: GeoGebra has no spacetimes"));
                        continue;
                    }
                    Quantity::Quadrance => {
                        skipped.push(format!("{tag}: GeoGebra has no quadrance"));
                        continue;
                    }
                };
                Some(cmd(command, ins(targets), "numeric"))
            }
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
            // Written below from its content, as texts are not made by a command.
            ObjectKind::Text { .. } => Some(Step {
                command: None,
                element: "text",
                body: String::new(),
            }),
            ObjectKind::Parametric {
                x,
                y,
                parameter,
                from,
                to,
            } => Some(cmd(
                "CurveCartesian",
                vec![
                    x.clone(),
                    y.clone(),
                    parameter.clone(),
                    from.to_string(),
                    to.to_string(),
                ],
                "curvecartesian",
            )),
            ObjectKind::LimitingParallel { .. }
            | ObjectKind::Horocycle { .. }
            | ObjectKind::Hypercycle { .. }
            | ObjectKind::Perspectivity { .. }
            | ObjectKind::Involution { .. }
            | ObjectKind::CommonPerpendicular { .. }
            | ObjectKind::Antipode { .. }
            | ObjectKind::Pole { .. }
            | ObjectKind::Polar { .. }
            | ObjectKind::PointAtInfinity { .. }
            | ObjectKind::ConicTangents { .. }
            | ObjectKind::Boost { .. }
            | ObjectKind::NullLine { .. }
            | ObjectKind::Hole { .. }
            | ObjectKind::Beam { .. }
            | ObjectKind::Infinity
            | ObjectKind::Orthogonal { .. }
            | ObjectKind::Apollonius { .. }
            | ObjectKind::CurveInversion { .. }
            | ObjectKind::MobiusImage { .. }
            | ObjectKind::MobiusCurve { .. }
            | ObjectKind::SteinerChain { .. }
            | ObjectKind::Gasket { .. }
            | ObjectKind::LimitSet { .. }
            | ObjectKind::Nearest { .. }
            | ObjectKind::Flow { .. }
            | ObjectKind::Built { .. }
            | ObjectKind::ConicPole { .. }
            | ObjectKind::HarmonicConjugate { .. }
            | ObjectKind::ProjectiveImage { .. }
            | ObjectKind::PaperCorner { .. }
            | ObjectKind::PaperEdge { .. }
            | ObjectKind::PaperMiddle
            | ObjectKind::PaperRim
            | ObjectKind::Fold { .. }
            | ObjectKind::FoldLayer { .. }
            | ObjectKind::Repeat { .. }
            | ObjectKind::Cut { .. }
            | ObjectKind::Completion { .. }
            | ObjectKind::GraphArea(_)
            | ObjectKind::ConicMatrix { .. } => {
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
        if let ObjectKind::Text {
            content,
            anchor,
            math,
            ..
        } = &object.kind
        {
            let live = construction.live_texts().remove(&id);
            if live.as_ref().is_some_and(|text| text.shown != *content) {
                skipped.push(format!(
                    "{tag}: written with the values it shows now, which no longer change"
                ));
            }
            let content = live.map_or(content.clone(), |text| text.shown);
            // There a text is all words or all one formula.
            let (content, latex) = if !*math {
                (content, "")
            } else if has_formulas(&content) {
                (whole(&content), "<isLaTeX val=\"true\"/>")
            } else {
                (plain_text(&content), "")
            };
            // GeoGebra's strings cannot hold a straight quote, and a line break must survive XML.
            let words = escape(&content.replace('"', "”")).replace('\n', "&#10;");
            let on_point = anchor
                .filter(|_| matches!(object.kind, ObjectKind::Text { position, .. } if position.length() == 0.0))
                .and_then(|p| names.get(&p));
            let start = match (on_point, construction.text_positions().get(&id)) {
                (Some(point), _) => format!("<startPoint exp=\"{}\"/>", escape(point)),
                (None, Some(at)) => {
                    format!("<startPoint x=\"{}\" y=\"{}\" z=\"1\"/>", at.x, at.y)
                }
                (None, None) => String::new(),
            };
            let _ = write!(
                body,
                "<expression label=\"{n}\" exp=\"&quot;{words}&quot;\"/>
<element type=\"text\" label=\"{n}\">{extras}{latex}{start}</element>
",
                n = escape(&name),
                extras = extras(object)
            );
            continue;
        }
        if let ObjectKind::Implicit { expression, refs } = &object.kind {
            let values = (!refs.is_empty()).then(|| construction.equation_with_values(id));
            let expression = values
                .as_ref()
                .and_then(Option::as_ref)
                .unwrap_or(expression);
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
        if let ObjectKind::PointAt { x, y, refs } = &object.kind {
            if refs.is_empty() {
                let _ = writeln!(
                    body,
                    "<expression label=\"{}\" exp=\"({}, {})\" type=\"point\"/>",
                    escape(&name),
                    escape(x),
                    escape(y)
                );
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

    if construction.geometry.symmetry.is_some() {
        skipped.push("the kaleidoscope: only the figure itself, without its copies".into());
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

/// A name not used yet, for a helper object that exists only in the written file.
fn fresh_name(wanted: &str, taken: &mut BTreeSet<String>) -> String {
    let mut name = wanted.to_string();
    let mut counter = 0;
    while !taken.insert(name.clone()) {
        counter += 1;
        name = format!("{wanted}_{counter}");
    }
    name
}

/// A hidden object GeoGebra needs as the input of another command.
fn hidden_helper(command: &str, inputs: &[String], name: &str, element: &str) -> String {
    let mut out = format!("<command name=\"{command}\"><input");
    for (i, input) in inputs.iter().enumerate() {
        let _ = write!(out, " a{i}=\"{}\"", escape(input));
    }
    let _ = writeln!(
        out,
        "/><output a0=\"{n}\"/></command>\n<element type=\"{element}\" label=\"{n}\"><show object=\"false\" label=\"false\"/></element>",
        n = escape(name)
    );
    out
}

/// Visibility, colour and layer of an object, as GeoGebra element children.
fn extras(object: &GeometryObject) -> String {
    let mut out = String::new();
    let style = object.style.clone().unwrap_or_default();
    let angle = matches!(
        object.kind,
        ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. }
    );
    let _ = write!(
        out,
        "<show object=\"{}\" label=\"{}\"/>",
        !object.hidden,
        style.name_shown
            || object.kind.is_point() && !style.name_hidden
            || angle && !style.size_hidden
    );
    if angle {
        // What stands beside it is its size, not its name.
        out.push_str("<labelMode val=\"2\"/>");
        if !style.square {
            out.push_str("<emphasizeRightAngle val=\"false\"/>");
        }
    }
    let decoration = if angle {
        style.arcs.saturating_sub(1)
    } else if style.ticks > 0 {
        style.ticks
    } else if style.parallel > 0 {
        3 + style.parallel
    } else {
        0
    };
    if decoration > 0 {
        let _ = write!(out, "<decoration type=\"{decoration}\"/>");
    }
    if let Some([x, y]) = style.name_offset.filter(|_| object.kind.is_point()) {
        let _ = write!(out, "<labelOffset x=\"{x:.0}\" y=\"{y:.0}\"/>");
    }
    if let Some(color) = style.color.as_deref() {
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
    use pnm_core::{Style, Vec2};

    #[test]
    fn an_inner_angle_keeps_its_size() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let p = c.add_point(Vec2::new(1.0, -3.0)).unwrap();
        let angle = c.add_angle(b, a, p).unwrap();
        for (inner, degrees) in [(false, 288.434_949), (true, 71.565_051)] {
            c.set_angle_inner(angle, inner).unwrap();
            let xml = export_geogebra(&c).xml;
            assert_eq!(xml.contains("allowReflexAngle"), inner);
            let back = crate::geogebra::import(&xml, None).unwrap().construction;
            let size = back.view_angles(back.view_map())[0].4.to_degrees();
            assert!((size - degrees).abs() < 1e-5, "{size}");
            assert!(back
                .objects
                .iter()
                .all(|o| !matches!(o.kind, ObjectKind::Angle { inner: true, .. })));
        }
    }

    #[test]
    fn the_name_of_a_point_keeps_its_place_and_stays_hidden() {
        let mut c = Construction::new();
        for (x, name_hidden, name_offset) in [
            (0.0, true, None),
            (1.0, false, Some([-25.0, 14.0])),
            (2.0, false, None),
        ] {
            let id = c.add_point(Vec2::new(x, 0.0)).unwrap();
            let style = pnm_core::Style {
                name_hidden,
                name_offset,
                ..Default::default()
            };
            c.set_style(id, Some(style)).unwrap();
        }
        let back = crate::geogebra::import(&export_geogebra(&c).xml, None).unwrap();
        let styles = |c: &Construction| -> Vec<_> {
            (c.objects().iter())
                .map(|o| o.style.clone().unwrap_or_default())
                .collect()
        };
        assert_eq!(styles(&back.construction), styles(&c));
    }

    #[test]
    fn the_name_of_a_curve_is_shown_there_and_back() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let shown = c.add_segment(a, b).unwrap();
        c.add_line(a, b).unwrap();
        c.show_name(shown, true).unwrap();
        let xml = export_geogebra(&c).xml;
        let back = crate::geogebra::import(&xml, None).unwrap().construction;
        let named: Vec<_> = (back.objects().iter())
            .filter(|o| o.style.as_ref().is_some_and(|s| s.name_shown))
            .map(|o| (o.label.as_deref(), &o.kind))
            .collect();
        assert!(
            matches!(named[..], [(Some("a"), ObjectKind::Segment { .. })]),
            "{named:?}"
        );
    }

    #[test]
    fn marks_go_there_and_back_as_decorations() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(4.0, 0.0)).unwrap();
        let p = c.add_point(Vec2::new(0.0, 3.0)).unwrap();
        let mark = |ticks, parallel, arcs, square, size_hidden| Style {
            ticks,
            parallel,
            arcs,
            square,
            size_hidden,
            ..Style::default()
        };
        let styles = [
            (c.add_segment(a, b).unwrap(), mark(3, 0, 0, false, false)),
            (c.add_line(b, p).unwrap(), mark(0, 2, 0, false, false)),
            (c.add_segment(a, p).unwrap(), Style::default()),
            (c.add_angle(b, a, p).unwrap(), mark(0, 0, 3, false, true)),
            (c.add_angle(a, b, p).unwrap(), mark(0, 0, 2, true, false)),
        ];
        for (id, style) in &styles {
            c.set_style(*id, Some(style.clone())).unwrap();
        }
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        for (tag, count) in [
            ("<decoration type=\"3\"/>", 1),
            ("<decoration type=\"5\"/>", 1),
            ("<decoration type=\"2\"/>", 1),
            ("<decoration type=\"1\"/>", 1),
            ("<emphasizeRightAngle val=\"false\"/>", 1),
        ] {
            assert_eq!(exported.xml.matches(tag).count(), count, "{tag}");
        }
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        let came: Vec<Style> = (back.construction.objects().iter())
            .filter(|o| !o.kind.is_point())
            .map(|o| o.style.clone().unwrap_or_default())
            .collect();
        assert_eq!(came, styles.map(|(_, style)| style));
        // Both on one segment are more than GeoGebra has.
        let both = c.add_segment(b, p).unwrap();
        c.set_style(both, Some(mark(1, 1, 0, false, false)))
            .unwrap();
        let skipped = export_geogebra(&c).skipped;
        assert!(
            matches!(&skipped[..], [one] if one.contains("ticks")),
            "{skipped:?}"
        );
    }

    #[test]
    fn decorations_that_have_no_mark_here_are_named_in_the_report() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
          <element type="point" label="B"><coords x="4" y="0" z="1"/></element>
          <element type="point" label="C"><coords x="0" y="4" z="1"/></element>
          <command name="Segment"><input a0="A" a1="B"/><output a0="f"/></command>
          <element type="segment" label="f"><decoration type="6"/></element>
          <command name="Angle"><input a0="B" a1="A" a2="C"/><output a0="u"/></command>
          <element type="angle" label="u"><decoration type="4"/></element>
        </construction></geogebra>"#;
        let back = crate::geogebra::import(xml, None).unwrap();
        let notes = (back.report.diagnostics.iter()).filter(|d| d.message.contains("marks"));
        assert_eq!(notes.count(), 2, "{:?}", back.report.diagnostics);
        let style = |label: &str| {
            let object = back.construction.objects().iter();
            let mut found = object.filter(|o| o.label.as_deref() == Some(label));
            found.next().unwrap().style.clone().unwrap()
        };
        assert_eq!((style("f").parallel, style("u").arcs), (2, 0));
        // GeoGebra writes only when a right angle has no square.
        assert!(style("u").square);
    }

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
    fn sliders_go_there_and_back_with_their_steps() {
        let slider = |name: &str, value, min, max, step| pnm_core::Parameter {
            name: name.into(),
            value,
            min,
            max,
            step,
        };
        let mut c = Construction::new();
        for one in [
            slider("n", 3.0, 1.0, 10.0, Some(1.0)),
            slider("a", 0.3, 0.0, 1.0, Some(0.1)),
            slider("k", 1.25, -2.0, 3.0, None),
        ] {
            c.set_parameter(one).unwrap();
        }
        c.add_formula("n x + k").unwrap();
        // An object of that name in GeoGebra would be the slider.
        let named = c.add_point(Vec2::new(1.0, 2.0)).unwrap();
        c.set_label(named, Some("a".into())).unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        assert_eq!(back.construction.parameters, c.parameters);
        assert_eq!(back.construction.objects().len(), 2);
    }

    #[test]
    fn a_point_by_its_coordinates_still_follows_the_sliders_when_it_comes_back() {
        let slider = |value| pnm_core::Parameter {
            name: "a".into(),
            value,
            min: -5.0,
            max: 5.0,
            step: None,
        };
        let mut c = Construction::new();
        c.set_parameter(slider(2.0)).unwrap();
        c.add_formula("P = (a^2, 1 - a)").unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        let mut back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        let c = &mut back.construction;
        let p = c.objects()[0].id;
        assert_eq!(c.objects()[0].label.as_deref(), Some("P"));
        assert_eq!(c.point_position(p), Some(Vec2::new(4.0, -1.0)));
        c.set_parameter(slider(-1.0)).unwrap();
        assert_eq!(c.point_position(p), Some(Vec2::new(1.0, 2.0)));
        // One that names an object stays where it is, and that is said.
        c.add_formula("(x(P) + 1, 0)").unwrap();
        let exported = export_geogebra(c);
        assert_eq!(exported.skipped.len(), 1, "{:?}", exported.skipped);
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        let q = back.construction.objects()[1].id;
        assert_eq!(
            back.construction.point_position(q),
            Some(Vec2::new(2.0, 0.0))
        );
    }

    #[test]
    fn a_kaleidoscope_is_written_without_its_copies_and_says_so() {
        let mut c = Construction::new();
        c.add_point(Vec2::new(0.4, 0.1)).unwrap();
        c.geometry.symmetry = Some(pnm_core::symmetry::SymmetryConfig {
            p: 4,
            q: 4,
            turns: false,
            plain: false,
        });
        let exported = export_geogebra(&c);
        assert_eq!(exported.skipped.len(), 1, "{:?}", exported.skipped);
        assert!(exported.skipped[0].contains("kaleidoscope"));
    }

    #[test]
    fn translations_compasses_offsets_and_measurements_come_back() {
        use pnm_core::measure::Quantity;
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.0, 4.0)).unwrap();
        let p = c.add_point(Vec2::new(1.0, 1.0)).unwrap();
        c.add_translation(p, a, b).unwrap();
        let circle = c.add_compass(p, a, b).unwrap();
        c.add_offset(a, 2.0, 90.0).unwrap();
        c.add_inversion(b, circle).unwrap();
        let q = c.add_point(Vec2::new(5.0, 0.0)).unwrap();
        c.add_triangle_centre(a, b, q, CentreKind::Incentre)
            .unwrap();
        c.add_conic_polar(q, circle).unwrap();
        c.add_measure(Quantity::Distance, vec![a, b]).unwrap();
        c.add_measure(Quantity::Radius, vec![circle]).unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        let at = |c: &Construction| {
            let mut all: Vec<(i64, i64)> = c
                .positions()
                .into_iter()
                .filter(|(id, _)| c.get(*id).is_some_and(|o| !o.hidden))
                .map(|(_, p)| ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64))
                .collect();
            all.sort_unstable();
            all
        };
        assert_eq!(at(&back.construction), at(&c));
    }

    #[test]
    fn texts_and_parametric_curves_come_back() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(1.0, 2.0)).unwrap();
        c.add_text("first line\nsecond \"line\"", Vec2::new(-1.0, 3.0), None)
            .unwrap();
        c.add_text("on A", Vec2::new(0.0, 0.0), Some(a)).unwrap();
        c.add_parametric("3cos(u)", "sin(2u)", "u", 0.0, std::f64::consts::TAU)
            .unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        let kinds: Vec<_> = back
            .construction
            .objects()
            .iter()
            .map(|o| &o.kind)
            .collect();
        assert!(matches!(
            kinds[1],
            ObjectKind::Text { content, .. } if content == "first line\nsecond ”line”"
        ));
        assert!(matches!(
            kinds[2],
            ObjectKind::Text {
                anchor: Some(_),
                ..
            }
        ));
        assert!(matches!(kinds[3], ObjectKind::Parametric { parameter, .. } if parameter == "u"));
    }

    #[test]
    fn formulas_in_texts_come_back_as_formulas_and_dollars_as_dollars() {
        let mut c = Construction::new();
        c.add_text(r"so $\frac{a}{b}$, \$5", Vec2::ZERO, None)
            .unwrap();
        c.add_text(r"\$5 and \{7\}", Vec2::new(0.0, 1.0), None)
            .unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.xml.contains(r"\text{so }\frac{a}{b}\text{, \$5}"));
        assert!(exported.xml.contains("&quot;$5 and {7}&quot;"));
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        let said: Vec<_> = back
            .construction
            .objects()
            .iter()
            .map(|o| match &o.kind {
                ObjectKind::Text { content, .. } => pnm_core::tex::plain_text(content),
                _ => panic!("a text"),
            })
            .collect();
        assert_eq!(said[0], "so a/b, $5");
        assert_eq!(
            back.construction
                .to_svg()
                .unwrap()
                .matches("$5 and {7}")
                .count(),
            1
        );
    }

    #[test]
    fn points_and_tangents_on_a_graph_come_back_and_what_cannot_is_named() {
        let mut c = Construction::new();
        let f = c.add_function("x^2/2").unwrap();
        let p = c.add_point_on(f, Vec2::new(2.0, 2.0)).unwrap();
        let t = c.add_tangent_at(p).unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        let at = back.construction.positions();
        assert!(at
            .values()
            .any(|q| (*q - Vec2::new(2.0, 2.0)).length() < 1e-9));
        let slope = |c: &Construction, id| {
            let line = c.straight_geometries()[&id];
            line.direction.y / line.direction.x
        };
        let tangent = back.construction.objects().last().unwrap().id;
        assert!((slope(&back.construction, tangent) - slope(&c, t)).abs() < 1e-9);

        // A value in a text is written as it is now; a region is not written at all.
        c.set_label(p, Some("P".into())).unwrap();
        c.add_text("y = {y(P)}", Vec2::new(0.0, 0.0), None).unwrap();
        c.add_formula("x + y <= 4").unwrap();
        let exported = export_geogebra(&c);
        assert!(exported.xml.contains("y = 2"));
        assert_eq!(exported.skipped.len(), 2, "{:?}", exported.skipped);
        assert!(exported.skipped[0].contains("values it shows now"));
        assert!(exported.skipped[1].contains("inequalities"));
    }

    #[test]
    fn meetings_of_graphs_come_back_where_they_were() {
        let mut c = Construction::new();
        let f = c.add_function("x^2").unwrap();
        let wave = c.add_function("sin(x)").unwrap();
        let g = c.add_function("x + 2").unwrap();
        let (a, b) = (c.add_point(Vec2::new(1.0, 0.5)), c.add_point(Vec2::ZERO));
        let line = c.add_line(a.unwrap(), b.unwrap()).unwrap();
        let mut points = c.add_graph_intersections(f, g, Vec2::ZERO).unwrap();
        points.extend(c.add_graph_intersections(line, f, Vec2::ZERO).unwrap());
        points.extend(
            c.add_graph_intersections(line, wave, Vec2::new(2.0, 1.0))
                .unwrap(),
        );
        assert_eq!(points.len(), 5);
        let exported = export_geogebra(&c);
        assert!(exported.skipped.is_empty(), "{:?}", exported.skipped);
        // The line runs to the left, and GeoGebra counts from the left.
        assert!(exported.xml.contains("a2=\"2\"") && exported.xml.contains("a2=\"(1.895"));
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        let places = |c: &Construction| -> Vec<Vec2> {
            let met = |o: &&GeometryObject| matches!(o.kind, ObjectKind::Intersection { .. });
            let of = |o: &GeometryObject| c.point_position(o.id).unwrap();
            c.objects().iter().filter(met).map(of).collect()
        };
        let (was, is) = (places(&c), places(&back.construction));
        assert_eq!(was.len(), is.len());
        assert!(
            was.iter().zip(&is).all(|(a, b)| a.distance(*b) < 1e-9),
            "{is:?}"
        );

        // What cannot be written is named.
        let level = c.add_formula("y - 0.5 = 0").unwrap();
        c.add_graph_intersections(wave, level, Vec2::ZERO).unwrap();
        let exported = export_geogebra(&c);
        assert_eq!(exported.skipped.len(), 1, "{:?}", exported.skipped);
        assert!(exported.skipped[0].contains("meets an equation"));
    }

    #[test]
    fn an_equation_is_written_with_the_numbers_its_points_give_it() {
        let mut c = Construction::new();
        let a = c.add_point(Vec2::new(0.0, 0.0)).unwrap();
        let b = c.add_point(Vec2::new(3.0, 4.0)).unwrap();
        c.set_label(a, Some("A".into())).unwrap();
        c.set_label(b, Some("B".into())).unwrap();
        let curve = c.add_formula("x^2 + y^2 = AB^2").unwrap();
        let on = c.add_point_on(curve, Vec2::new(0.0, 9.0)).unwrap();
        let exported = export_geogebra(&c);
        assert_eq!(exported.skipped.len(), 1, "{:?}", exported.skipped);
        assert!(exported.skipped[0].contains("does not follow"));
        let back = crate::geogebra::import(&exported.xml, None).unwrap();
        assert_eq!(back.report.skipped, 0, "{:#?}", back.report);
        assert_eq!(back.construction.objects().len(), 4);
        let last = back.construction.objects().last().unwrap().id;
        let at = |c: &Construction, id| c.point_position(id).unwrap();
        assert!((at(&back.construction, last) - at(&c, on)).length() < 1e-9);

        // Without a value there is nothing to write, for it and for the point on it.
        let gone = c.add_formula("x = 1/(x(A) - x(A))").unwrap();
        c.add_point_on(curve, Vec2::new(1.0, 9.0)).unwrap();
        let exported = export_geogebra(&c);
        assert_eq!(exported.skipped.len(), 2, "{:?}", exported.skipped);
        assert!(exported.skipped[1].contains(&format!("object {}", gone.0)));
        assert!(exported.skipped[1].contains("not defined now"));
    }
}

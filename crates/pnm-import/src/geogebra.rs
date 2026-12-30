//! GeoGebra `geogebra.xml` importer.
//!
//! GeoGebra's `.ggb` file is an ordinary ZIP archive whose `geogebra.xml` entry holds the construction.
//! This module reads that XML (unpacking the ZIP is the host's job, so the engine needs no archive code).
//! Only the documented, public XML structure is read; no GeoGebra source code is used.
//!
//! Compatibility level reached: **semantic** for the supported commands below (the object stays
//! editable and keeps its dependencies); everything else is reported as unsupported.

use crate::{Diagnostic, ImportError, ImportReport, Imported, Severity};
use pnm_core::euclid::CentreKind;
use pnm_core::measure::Quantity;
use pnm_core::metadata::{MAX_SKIPPED_ITEMS, MAX_SKIPPED_XML_BYTES};
use pnm_core::{
    Construction, Dash, GeometryError, ImportSource, ObjectId, ObjectKind, SkippedItem, Style,
    Vec2, MAX_ABS_COORDINATE, MAX_NAME_OFFSET, MAX_OBJECTS, MAX_PARALLEL, MAX_PROJECT_BYTES,
};
mod space3d;

use roxmltree::{Document, Node, ParsingOptions};
use std::collections::HashMap;

const NODE_LIMIT: u32 = 2_000_000;
/// Stored coordinates and recomputed positions farther apart than this are reported as a mismatch.
const POSITION_TOLERANCE: f64 = 1e-6;

pub fn import(xml: &str, file_name: Option<&str>) -> Result<Imported, ImportError> {
    if xml.len() > MAX_PROJECT_BYTES {
        return Err(ImportError::TooLarge(MAX_PROJECT_BYTES));
    }
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: NODE_LIMIT,
    };
    let doc = Document::parse_with_options(xml, options)
        .map_err(|e| ImportError::NotXml(e.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "geogebra" {
        return Err(ImportError::NotGeoGebra);
    }
    let construction_node = root
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "construction")
        .ok_or(ImportError::NotGeoGebra)?;
    let version = root.attribute("format").map(str::to_string);

    let mut run = Run::new(xml, version.clone());
    run.construction.metadata.generator =
        format!("PnM {} (GeoGebra import)", env!("CARGO_PKG_VERSION"));
    if let Some(title) = construction_node
        .attribute("title")
        .filter(|t| !t.is_empty())
    {
        run.construction.metadata.title = Some(title.chars().take(256).collect());
    }

    // Elements by label, so commands can look up their outputs' stored coordinates and styles.
    let mut elements: HashMap<&str, Node> = HashMap::new();
    for node in construction_node
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "element")
    {
        if let Some(label) = node.attribute("label") {
            elements.insert(label, node);
        }
    }

    // `<expression label="f" exp="f(x) = x^2"/>` carries the formula of a function element.
    for node in construction_node
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "expression")
    {
        if let (Some(label), Some(exp)) = (node.attribute("label"), node.attribute("exp")) {
            run.expressions.insert(label.to_string(), exp.to_string());
        }
    }
    let handled_3d = run.import_space(construction_node, &elements);
    let mut consumed: Vec<String> = Vec::new();
    for node in construction_node.children().filter(Node::is_element) {
        match node.tag_name().name() {
            "command" => {
                let outputs = attributes(node, "output");
                consumed.extend(outputs.iter().cloned());
                if !outputs.is_empty() && outputs.iter().all(|o| handled_3d.contains(o)) {
                    continue;
                }
                run.command(node, &outputs, &elements);
            }
            "element" => {
                let Some(label) = node.attribute("label") else {
                    continue;
                };
                // Elements that a command already produced are handled with that command.
                if consumed.iter().any(|c| c == label) || handled_3d.contains(label) {
                    continue;
                }
                run.free_element(node, label);
            }
            _ => {}
        }
    }
    Ok(run.finish(file_name))
}

/// `<input a0=".." a1=".."/>` style attribute lists, in index order.
fn attributes(command: Node, child: &str) -> Vec<String> {
    let Some(node) = command
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == child)
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for index in 0.. {
        match node.attribute(format!("a{index}").as_str()) {
            Some(value) => out.push(value.to_string()),
            None => break,
        }
    }
    out
}

struct Run<'x> {
    xml: &'x str,
    version: Option<String>,
    construction: Construction,
    ids: HashMap<String, ObjectId>,
    expressions: HashMap<String, String>,
    /// Source objects whose import failed, with the reason; dependants are skipped in turn.
    failed: HashMap<String, String>,
    skipped: Vec<SkippedItem>,
    diagnostics: Vec<Diagnostic>,
    total: usize,
    imported: usize,
}

impl<'x> Run<'x> {
    fn new(xml: &'x str, version: Option<String>) -> Self {
        Self {
            xml,
            version,
            construction: Construction::new(),
            ids: HashMap::new(),
            expressions: HashMap::new(),
            failed: HashMap::new(),
            skipped: Vec::new(),
            diagnostics: Vec::new(),
            total: 0,
            imported: 0,
        }
    }

    fn note(&mut self, severity: Severity, label: Option<&str>, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic {
            severity,
            label: label.map(str::to_string),
            message: message.into(),
        });
    }

    fn skip(&mut self, node: Node, labels: &[String], command: Option<&str>, reason: String) {
        for label in labels {
            self.total += 1;
            self.failed.insert(label.clone(), reason.clone());
            self.note(Severity::Unsupported, Some(label), reason.clone());
        }
        if labels.is_empty() {
            self.total += 1;
            self.note(Severity::Unsupported, None, reason);
        }
        if self.skipped.len() < MAX_SKIPPED_ITEMS {
            let range = node.range();
            let mut end = range.end.min(range.start + MAX_SKIPPED_XML_BYTES);
            while !self.xml.is_char_boundary(end) {
                end -= 1;
            }
            self.skipped.push(SkippedItem {
                label: labels.first().cloned(),
                element_type: node
                    .attribute("type")
                    .unwrap_or(node.tag_name().name())
                    .to_string(),
                command: command.map(str::to_string),
                xml: self.xml[range.start..end].to_string(),
            });
        }
    }

    fn accept(&mut self, label: &str, id: ObjectId, element: Option<Node>) {
        self.total += 1;
        self.imported += 1;
        self.ids.insert(label.to_string(), id);
        let _ = self
            .construction
            .set_label(id, Some(label.chars().take(64).collect()));
        if let Some(element) = element {
            self.apply_style(label, id, element);
            if element
                .children()
                .any(|n| n.tag_name().name() == "show" && n.attribute("object") == Some("false"))
            {
                let _ = self.construction.set_hidden(id, true);
                self.note(
                    Severity::Info,
                    Some(label),
                    "hidden in the source; imported hidden",
                );
            }
        }
    }

    /// Dash, thickness, point size, (visible) colour and the name's place from the element's style tags.
    fn apply_style(&mut self, label: &str, id: ObjectId, element: Node) {
        let tag = |name: &str| {
            element
                .children()
                .find(|n| n.is_element() && n.tag_name().name() == name)
        };
        let mut style = Style::default();
        if let Some(line) = tag("lineStyle") {
            style.dash = match line.attribute("type") {
                Some("10") | Some("15") => Dash::Dashed,
                Some("20") => Dash::Dotted,
                Some("30") => Dash::DashDot,
                _ => Dash::Solid,
            };
            if let Some(thickness) = line
                .attribute("thickness")
                .and_then(|t| t.parse::<f64>().ok())
                .filter(|t| *t != 5.0)
            {
                style.width = Some((thickness * 0.34).clamp(0.5, 12.0));
            }
        }
        if let Some(size) = tag("pointSize")
            .and_then(|n| n.attribute("val"))
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| *v != 5.0)
        {
            style.point_size = Some((size * 0.88).clamp(1.0, 14.0));
        }
        if self.construction.get(id).is_some_and(|o| o.kind.is_point()) {
            style.name_hidden =
                tag("show").is_some_and(|show| show.attribute("label") == Some("false"));
            // Both programs count from their usual place for a name, in pixels to the right and down.
            style.name_offset = tag("labelOffset").and_then(|offset| {
                let read = |axis: &str| -> Option<f64> {
                    let v: f64 = offset.attribute(axis)?.parse().ok()?;
                    v.is_finite()
                        .then(|| v.clamp(-MAX_NAME_OFFSET, MAX_NAME_OFFSET))
                };
                Some([read("x")?, read("y")?])
            });
        }
        // The name itself, and not a caption or a value in its place.
        let mode = tag("labelMode").and_then(|n| n.attribute("val"));
        style.name_shown = tag("show").and_then(|show| show.attribute("label")) == Some("true")
            && matches!(mode, None | Some("0"))
            && self
                .construction
                .get(id)
                .is_some_and(|o| o.kind.is_named_curve());
        let kind = self.construction.get(id).map(|o| &o.kind);
        let angle = matches!(
            kind,
            Some(ObjectKind::Angle { .. } | ObjectKind::LineAngle { .. })
        );
        if angle {
            style.square =
                tag("emphasizeRightAngle").and_then(|n| n.attribute("val")) != Some("false");
            style.size_hidden =
                tag("show").is_some_and(|show| show.attribute("label") == Some("false"));
        }
        let decoration = tag("decoration")
            .and_then(|n| n.attribute("type"))
            .and_then(|v| v.parse::<u8>().ok())
            .unwrap_or(0);
        let straight = kind.is_some_and(ObjectKind::is_straight);
        match decoration {
            0 => {}
            1 | 2 if angle => style.arcs = decoration + 1,
            1..=3 if straight => style.ticks = decoration,
            4..=6 if straight => style.parallel = (decoration - 3).min(MAX_PARALLEL),
            _ => {}
        }
        if decoration > 2 && angle || decoration > 5 && straight {
            self.note(
                Severity::Info,
                Some(label),
                "its marks are ones PnM does not have; it has the nearest it does have",
            );
        }
        if let Some(color) = tag("objColor") {
            let channel = |name: &str| color.attribute(name).and_then(|v| v.parse::<u8>().ok());
            if let (Some(r), Some(g), Some(b)) = (channel("r"), channel("g"), channel("b")) {
                let luminance =
                    (0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)) / 255.0;
                if luminance >= 0.3 {
                    style.color = Some(format!("#{r:02x}{g:02x}{b:02x}"));
                } else if (r, g, b) != (0, 0, 0) {
                    self.note(
                        Severity::Info,
                        Some(label),
                        "dark colour not imported (it would be invisible on the black canvas)",
                    );
                }
            }
        }
        if let Some(layer) = tag("layer")
            .and_then(|n| n.attribute("val"))
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|l| *l > 0)
        {
            let _ = self
                .construction
                .set_layer(id, layer.min(pnm_core::MAX_LAYER));
        }
        if !style.is_default() {
            let _ = self.construction.set_style(id, Some(style));
        }
    }

    fn free_element(&mut self, node: Node, label: &str) {
        let kind = node.attribute("type").unwrap_or("");
        if self.construction.object_count() >= MAX_OBJECTS {
            self.skip(
                node,
                &[label.to_string()],
                None,
                "object limit reached".into(),
            );
            return;
        }
        match kind {
            // `A + (dx, dy)` is a point at a fixed offset from another; keep it attached.
            "point" if self.offset_of(label).is_some() => {
                let Some((from, length, degrees)) = self.offset_of(label) else {
                    return;
                };
                match self.construction.add_offset(from, length, degrees) {
                    Ok(id) => self.accept(label, id, Some(node)),
                    Err(error) => self.skip(node, &[label.to_string()], None, error.to_string()),
                }
            }
            // `(c - a, b)` is a point that follows the sliders, or the points it names.
            "point" if self.moving_pair(label).is_some() => {
                let Some(pair) = self.moving_pair(label) else {
                    return;
                };
                match self.construction.add_formula(&pair) {
                    Ok(id) => self.accept(label, id, Some(node)),
                    Err(error) => self.skip(node, &[label.to_string()], None, error.to_string()),
                }
            }
            "point" => match point_coords(node) {
                Some(position) => match self.construction.add_point(position) {
                    Ok(id) => self.accept(label, id, Some(node)),
                    Err(error) => self.skip(node, &[label.to_string()], None, error.to_string()),
                },
                None => self.skip(
                    node,
                    &[label.to_string()],
                    None,
                    "point at infinity or with invalid coordinates".into(),
                ),
            },
            "line" => match line_coords(node) {
                // A line stored only as ax + by + c = 0 is rebuilt from two hidden helper points on it.
                Some((a, b, c)) => {
                    let (p, q) = if b.abs() >= a.abs() {
                        ((0.0, -c / b), (1.0, -(c + a) / b))
                    } else {
                        ((-c / a, 0.0), (-(c + b) / a, 1.0))
                    };
                    let made = (|| -> Result<ObjectId, String> {
                        let first = self.helper_point(p.0, p.1)?;
                        let second = self.helper_point(q.0, q.1)?;
                        self.construction
                            .add_line(first, second)
                            .map_err(|e| e.to_string())
                    })();
                    match made {
                        Ok(id) => {
                            self.accept(label, id, Some(node));
                            self.note(
                                Severity::Info,
                                Some(label),
                                "free line rebuilt through two hidden helper points",
                            );
                        }
                        Err(reason) => self.skip(node, &[label.to_string()], None, reason),
                    }
                }
                None => self.skip(
                    node,
                    &[label.to_string()],
                    None,
                    "free line without coordinates".into(),
                ),
            },
            // A free vector: drawn from its start point (the origin unless given) to start + coordinates.
            "vector" => match point_coords_free(node) {
                Some((x, y)) => {
                    let (sx, sy) = start_point(node).unwrap_or((0.0, 0.0));
                    let made = (|| -> Result<ObjectId, String> {
                        let start = self.helper_point(sx, sy)?;
                        let tip = self
                            .construction
                            .add_point(Vec2::new(sx + x, sy + y))
                            .map_err(|e| e.to_string())?;
                        let id = self
                            .construction
                            .add_segment(start, tip)
                            .map_err(|e| e.to_string())?;
                        let mut style = self
                            .construction
                            .get(id)
                            .and_then(|o| o.style.clone())
                            .unwrap_or_default();
                        style.arrow = true;
                        let _ = self.construction.set_style(id, Some(style));
                        Ok(id)
                    })();
                    match made {
                        Ok(id) => {
                            self.accept(label, id, Some(node));
                            self.note(
                                Severity::Info,
                                Some(label),
                                "free vector drawn between its start and a movable end point",
                            );
                        }
                        Err(reason) => self.skip(node, &[label.to_string()], None, reason),
                    }
                }
                None => self.skip(
                    node,
                    &[label.to_string()],
                    None,
                    "vector without usable coordinates".into(),
                ),
            },
            "function" => {
                let formula = self.expressions.get(label).cloned();
                let body = formula.as_deref().map(|f| {
                    f.rsplit_once('=')
                        .map_or(f, |(_, rhs)| rhs)
                        .trim()
                        .to_string()
                });
                match body.map(|b| self.construction.add_function(&b)) {
                    Some(Ok(id)) => self.accept(label, id, Some(node)),
                    Some(Err(error)) => self.skip(
                        node,
                        &[label.to_string()],
                        None,
                        format!("function formula not supported: {error}"),
                    ),
                    None => self.skip(
                        node,
                        &[label.to_string()],
                        None,
                        "function without a formula".into(),
                    ),
                }
            }
            // A curve given by an equation in x and y, such as `x^2 + y^2 = 1`.
            "implicitpoly" => match self.expressions.get(label).cloned() {
                Some(formula) => match self.construction.add_formula(&formula) {
                    Ok(id) => self.accept(label, id, Some(node)),
                    Err(error) => self.skip(
                        node,
                        &[label.to_string()],
                        None,
                        format!("equation not supported: {error}"),
                    ),
                },
                None => self.skip(
                    node,
                    &[label.to_string()],
                    None,
                    "implicit curve without an equation".into(),
                ),
            },
            other if other.ends_with("3d") || other == "quadric" || other == "plane3d" => {
                self.skip(
                    node,
                    &[label.to_string()],
                    None,
                    "3D objects are not supported (3D is a research prototype only)".into(),
                );
            }
            "text" if self.import_text(node, label) => {}
            // A list only groups objects, which are imported on their own.
            "list" => {
                self.total += 1;
                self.note(
                    Severity::Info,
                    Some(label),
                    "a list only groups objects: its members are imported, the grouping is not kept",
                );
                self.failed
                    .insert(label.to_string(), "lists are not imported".into());
            }
            // Plain numbers and angles are parameters used by other commands; they carry no drawing.
            "numeric" if self.import_parameter(node, label) => {}
            "conic" if self.import_conic_equation(node, label) => {}
            "numeric" | "angle" | "boolean" | "text" => {
                self.total += 1;
                self.note(
                    Severity::Info,
                    Some(label),
                    format!("{kind} value not imported (only sliders and fixed texts are kept)"),
                );
                self.failed
                    .insert(label.to_string(), format!("{kind} values are not imported"));
            }
            other => self.skip(
                node,
                &[label.to_string()],
                None,
                format!("free {other} objects are not supported"),
            ),
        }
    }

    /// A text with fixed words (`"..."`), at a place or on a point. Texts built from values are not
    /// imported (they are reported by the caller).
    fn import_text(&mut self, node: Node, label: &str) -> bool {
        let Some(words) = self
            .expressions
            .get(label)
            .and_then(|e| e.trim().strip_prefix('"')?.strip_suffix('"'))
            .filter(|words| !words.contains('"') && !words.trim().is_empty())
            .map(str::to_string)
        else {
            return false;
        };
        let latex = node
            .children()
            .any(|n| n.tag_name().name() == "isLaTeX" && n.attribute("val") == Some("true"));
        let words = if latex {
            // A formula stands on one line, and its own dollar signs are none of ours.
            let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
            format!("${}$", line.replace("\\$", "$").replace('$', "\\$"))
        } else {
            pnm_core::tex::literal(&words)
        };
        let start = node
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "startPoint");
        let anchor = start
            .and_then(|s| s.attribute("exp"))
            .and_then(|point| self.ids.get(point).copied());
        let position = match (anchor, start) {
            (Some(_), _) => Vec2::new(0.0, 0.0),
            (None, Some(s)) => {
                let number = |name: &str| s.attribute(name).and_then(|v| v.parse::<f64>().ok());
                let w = number("z").unwrap_or(1.0);
                match (number("x"), number("y")) {
                    (Some(x), Some(y)) if w != 0.0 => Vec2::new(x / w, y / w),
                    _ => return false,
                }
            }
            // A text pinned to the screen has no place in the plane.
            (None, None) => return false,
        };
        match self.construction.add_text(&words, position, anchor) {
            Ok(id) => self.accept(label, id, Some(node)),
            Err(_) => return false,
        }
        true
    }

    /// `CurveCartesian(x(t), y(t), t, from, to)`.
    fn parametric(&mut self, inputs: &[String]) -> Result<ObjectId, String> {
        let [x, y, parameter, from, to] = inputs else {
            return Err("only plane parametric curves are supported".into());
        };
        let bound = |text: &str| {
            pnm_core::expr::Expr::parse(text)
                .ok()
                .map(|e| e.eval(0.0))
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("the curve's range \"{text}\" is not a number"))
        };
        self.construction
            .add_parametric(x, y, parameter, bound(from)?, bound(to)?)
            .map_err(|e| e.to_string())
    }

    /// The base point, length and direction of a point written as `A + (dx, dy)`.
    fn offset_of(&self, label: &str) -> Option<(ObjectId, f64, f64)> {
        let (base, shift) = self.expressions.get(label)?.split_once('+')?;
        let base = *self.ids.get(base.trim())?;
        let (x, y) = shift
            .trim()
            .strip_prefix('(')?
            .strip_suffix(')')?
            .split_once(',')?;
        let (x, y): (f64, f64) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
        let length = x.hypot(y);
        (length > 0.0 && length.is_finite()).then(|| (base, length, y.atan2(x).to_degrees()))
    }

    /// The coordinates of a point that are not only two numbers, as `(c - a, b)`.
    fn moving_pair(&self, label: &str) -> Option<String> {
        let text = self.expressions.get(label)?.trim();
        let inside = text.strip_prefix('(')?.strip_suffix(')')?;
        let number = |part: &str| part.trim().parse::<f64>().is_ok();
        let moves = !inside.split(',').all(number) && self.construction.is_point_formula(text);
        moves.then(|| text.to_string())
    }

    /// A free conic given by its matrix: `A0 x² + A1 y² + A2 + 2 A3 xy + 2 A4 x + 2 A5 y = 0`.
    fn import_conic_equation(&mut self, node: Node, label: &str) -> bool {
        let Some(matrix) = node
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "matrix")
        else {
            return false;
        };
        let read = |name: &str| matrix.attribute(name).and_then(|v| v.parse::<f64>().ok());
        let (Some(a0), Some(a1), Some(a2), Some(a3), Some(a4), Some(a5)) = (
            read("A0"),
            read("A1"),
            read("A2"),
            read("A3"),
            read("A4"),
            read("A5"),
        ) else {
            return false;
        };
        let Ok(id) =
            self.construction
                .add_conic_equation([a0, 2.0 * a3, a1, 2.0 * a4, 2.0 * a5, a2])
        else {
            self.skip(
                node,
                &[label.to_string()],
                None,
                "this conic is degenerate (a line pair, a point or empty)".into(),
            );
            return true;
        };
        self.accept(label, id, Some(node));
        true
    }

    /// A numeric element becomes a named parameter (slider) that formulas can use.
    fn import_parameter(&mut self, node: Node, label: &str) -> bool {
        let Some(value) = element_value(node) else {
            return false;
        };
        let slider = node
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "slider");
        let read = |name: &str| {
            slider
                .and_then(|s| s.attribute(name))
                .and_then(|v| v.parse::<f64>().ok())
        };
        let (min, max) = (
            read("min").unwrap_or(-10.0).min(value),
            read("max").unwrap_or(10.0).max(value),
        );
        let mut parameter = pnm_core::Parameter {
            name: label.to_string(),
            value,
            min,
            max,
            step: None,
        };
        // Every number has a step in the file, but only a slider moves by it.
        let given = (node.children())
            .find(|n| n.is_element() && n.tag_name().name() == "animation")
            .and_then(|n| n.attribute("step"));
        if let (Some(_), Some(given)) = (slider, given) {
            let mut stepped = parameter.clone();
            stepped.step = given.parse().ok();
            if stepped.step.is_some() && stepped.validate().is_ok() {
                stepped.settle();
            }
            let kept = (stepped.step).is_some_and(|step| {
                (stepped.value - value).abs() <= pnm_core::PARAMETER_TOLERANCE * step
            });
            if kept && stepped.validate().is_ok() {
                parameter = stepped;
            } else {
                self.note(
                    Severity::Warning,
                    Some(label),
                    format!("its step {given} was left out: the slider does not stand on one of its steps"),
                );
            }
        }
        if self.construction.set_parameter(parameter).is_err() {
            return false;
        }
        self.total += 1;
        self.imported += 1;
        self.note(
            Severity::Info,
            Some(label),
            "imported as a parameter that formulas can use",
        );
        true
    }

    fn id_of(&self, label: &str) -> Result<ObjectId, String> {
        if let Some(reason) = self.failed.get(label) {
            return Err(format!(
                "depends on {label}, which was not imported ({reason})"
            ));
        }
        self.ids
            .get(label)
            .copied()
            .ok_or_else(|| format!("refers to {label}, which is not an imported object"))
    }

    /// Makes every input resolvable: GeoGebra's built-in axes become hidden helper lines, and
    /// inline commands such as `Segment[C, D]` become hidden helper objects. Plain numbers and
    /// unknown labels are left alone; the command itself decides whether it needs them.
    fn prepare(&mut self, inputs: &[String], elements: &HashMap<&str, Node>) -> Result<(), String> {
        for label in inputs {
            if self.ids.contains_key(label) || self.failed.contains_key(label) {
                continue;
            }
            if label == "xAxis" || label == "yAxis" {
                let origin = self.helper_point(0.0, 0.0)?;
                let unit = if label == "xAxis" {
                    self.helper_point(1.0, 0.0)?
                } else {
                    self.helper_point(0.0, 1.0)?
                };
                let line = self
                    .construction
                    .add_line(origin, unit)
                    .map_err(|e| e.to_string())?;
                self.hide_helper(line, label);
                self.ids.insert(label.clone(), line);
                continue;
            }
            if let Some((name, args)) = split_inline(label) {
                self.prepare(&args, elements)?;
                // Build it as a helper; on failure the whole command is reported as skipped.
                self.build(&name, &args, std::slice::from_ref(label), elements)?;
                if let Some(id) = self.ids.get(label).copied() {
                    let _ = self.construction.set_hidden(id, true);
                    // Helpers are not source objects: undo the counters `accept` kept.
                    self.total -= 1;
                    self.imported -= 1;
                }
            }
        }
        Ok(())
    }

    fn helper_point(&mut self, x: f64, y: f64) -> Result<ObjectId, String> {
        let key = format!("~point({x},{y})");
        if let Some(id) = self.ids.get(&key) {
            return Ok(*id);
        }
        let id = self
            .construction
            .add_point(Vec2::new(x, y))
            .map_err(|e| e.to_string())?;
        self.hide_helper(id, &key);
        self.ids.insert(key, id);
        Ok(id)
    }

    fn hide_helper(&mut self, id: ObjectId, label: &str) {
        let _ = self.construction.set_hidden(id, true);
        let _ = self
            .construction
            .set_label(id, Some(label.chars().take(64).collect()));
    }

    fn command(&mut self, node: Node, outputs: &[String], elements: &HashMap<&str, Node>) {
        let name = node.attribute("name").unwrap_or("");
        let inputs = attributes(node, "input");
        match self.build(name, &inputs, outputs, elements) {
            Ok(()) => {}
            Err(reason) => self.skip(node, outputs, Some(name), reason),
        }
    }

    fn is_function(&self, id: ObjectId) -> bool {
        self.construction
            .get(id)
            .is_some_and(|o| matches!(o.kind, ObjectKind::Function { .. }))
    }

    /// Makes the points where a graph meets a line or another graph, each where the file has it.
    fn meetings_of_graph(
        &mut self,
        [first, second]: [ObjectId; 2],
        outputs: &[String],
        elements: &HashMap<&str, Node>,
    ) -> Result<(), String> {
        for (slot, label) in outputs.iter().enumerate() {
            let place = self.stored_position(outputs, elements, slot);
            let made = place.map(|near| {
                self.construction
                    .add_graph_intersections(first, second, near)
                    .map_err(|e| e.to_string())
            });
            let made = made.unwrap_or(Err("it has no place in the file".into()));
            let there = |c: &Construction, id: ObjectId| {
                place
                    .zip(c.point_position(id))
                    .is_some_and(|(e, a)| e.distance(a) <= POSITION_TOLERANCE * e.length().max(1.0))
            };
            // Polynomials come with all their meetings; the others have an output of their own, or are not wanted.
            let ids = made.as_ref().map_or(&[][..], Vec::as_slice);
            let chosen = ids
                .iter()
                .copied()
                .find(|id| there(&self.construction, *id));
            for id in ids.iter().filter(|id| Some(**id) != chosen) {
                let _ = self.construction.remove_object(*id);
            }
            let why = match (chosen, made) {
                (Some(id), _) => {
                    self.accept(label, id, elements.get(label.as_str()).copied());
                    continue;
                }
                (None, Err(why)) => why,
                (None, Ok(_)) => {
                    "the intersection does not exist with the imported geometry".into()
                }
            };
            if slot == 0 {
                return Err(why);
            }
            self.total += 1;
            self.failed
                .insert(label.clone(), "intersection does not exist".into());
            self.note(Severity::Unsupported, Some(label), &why);
        }
        Ok(())
    }

    fn stored_position(
        &self,
        outputs: &[String],
        elements: &HashMap<&str, Node>,
        slot: usize,
    ) -> Option<Vec2> {
        elements
            .get(outputs.get(slot)?.as_str())
            .copied()
            .and_then(point_coords)
    }

    fn check_position(&mut self, label: &str, id: ObjectId, expected: Option<Vec2>) {
        if let (Some(expected), Some(actual)) = (expected, self.construction.point_position(id)) {
            if expected.distance(actual) > POSITION_TOLERANCE * expected.length().max(1.0) {
                self.note(
                    Severity::Warning,
                    Some(label),
                    format!(
                        "computed position ({:.6}, {:.6}) differs from the file's ({:.6}, {:.6})",
                        actual.x, actual.y, expected.x, expected.y
                    ),
                );
            }
        }
    }

    fn build(
        &mut self,
        name: &str,
        inputs: &[String],
        outputs: &[String],
        elements: &HashMap<&str, Node>,
    ) -> Result<(), String> {
        let geo = |e: GeometryError| e.to_string();
        let first = outputs
            .first()
            .map(String::as_str)
            .ok_or("command without output")?;
        let element = elements.get(first).copied();
        if matches!(name, "CurveCartesian" | "Curve") {
            let id = self.parametric(inputs)?;
            self.accept(first, id, element);
            return Ok(());
        }
        let kind_of = |label: &str| {
            elements
                .get(label)
                .and_then(|n| n.attribute("type"))
                .unwrap_or("")
        };
        let want = |n: usize| -> Result<(), String> {
            if inputs.len() == n {
                Ok(())
            } else {
                Err(format!(
                    "{name} with {} arguments is not supported",
                    inputs.len()
                ))
            }
        };
        self.prepare(inputs, elements)?;
        let ids: Vec<ObjectId> = match name {
            // Arguments that are numbers or expressions are handled per command below.
            "Rotate" | "Dilate" | "Intersect" | "Intersection" | "IntersectPath" => Vec::new(),
            "Point" if !inputs.is_empty() => vec![self.id_of(&inputs[0])?],
            "TriangleCenter" if inputs.len() == 4 => inputs[..3]
                .iter()
                .map(|l| self.id_of(l))
                .collect::<Result<_, _>>()?,
            "Circle"
                if inputs.len() == 2
                    && !self.ids.contains_key(&inputs[1])
                    && !inputs[1].contains('[') =>
            {
                vec![self.id_of(&inputs[0])?]
            }
            _ => inputs
                .iter()
                .map(|l| self.id_of(l))
                .collect::<Result<_, _>>()?,
        };
        let id = match name {
            "Segment" => {
                want(2)?;
                self.construction.add_segment(ids[0], ids[1]).map_err(geo)?
            }
            "Ray" => {
                want(2)?;
                self.construction.add_ray(ids[0], ids[1]).map_err(geo)?
            }
            "Line" => {
                want(2)?;
                // Line(point, line) is the parallel through the point; Line(point, point) is the line through both.
                if matches!(kind_of(&inputs[1]), "line" | "segment" | "ray") {
                    self.construction
                        .add_parallel(ids[0], ids[1])
                        .map_err(geo)?
                } else {
                    self.construction.add_line(ids[0], ids[1]).map_err(geo)?
                }
            }
            "Circle" => match inputs.len() {
                2 if kind_of(&inputs[1]) == "point" => {
                    self.construction.add_circle(ids[0], ids[1]).map_err(geo)?
                }
                2 if ids.len() == 2 => {
                    // Circle(centre, segment): radius is the segment's length, kept live (the compass).
                    let (a, b) = match self.construction.get(ids[1]).map(|o| &o.kind) {
                        Some(ObjectKind::Segment { start, end }) => (*start, *end),
                        _ => {
                            return Err(
                                "circle radius must be a number, a point or a segment".into()
                            )
                        }
                    };
                    self.construction.add_compass(ids[0], a, b).map_err(geo)?
                }
                2 => {
                    let radius: f64 = inputs[1]
                        .trim()
                        .parse()
                        .ok()
                        .or_else(|| {
                            elements
                                .get(inputs[1].as_str())
                                .copied()
                                .and_then(element_value)
                        })
                        .ok_or("circle radius is not a plain number")?;
                    self.construction
                        .add_circle_radius(ids[0], radius)
                        .map_err(geo)?
                }
                3 => self
                    .construction
                    .add_circle_three(ids[0], ids[1], ids[2])
                    .map_err(geo)?,
                n => return Err(format!("Circle with {n} arguments is not supported")),
            },
            "Center" if inputs.len() == 1 => {
                let id = self.construction.add_center(ids[0]).map_err(geo)?;
                let expected = self.stored_position(outputs, elements, 0);
                self.accept(first, id, element);
                self.check_position(first, id, expected);
                return Ok(());
            }
            "Midpoint" | "Center" if inputs.len() == 2 => {
                let id = self
                    .construction
                    .add_midpoint(ids[0], ids[1])
                    .map_err(geo)?;
                let expected = self.stored_position(outputs, elements, 0);
                self.accept(first, id, element);
                self.check_position(first, id, expected);
                return Ok(());
            }
            "PerpendicularLine" | "OrthogonalLine" => {
                want(2)?;
                self.construction
                    .add_perpendicular(ids[0], ids[1])
                    .map_err(geo)?
            }
            "PerpendicularBisector" | "LineBisector" => {
                want(2)?;
                self.construction
                    .add_perpendicular_bisector(ids[0], ids[1])
                    .map_err(geo)?
            }
            "AngularBisector" | "AngleBisector" => {
                want(3)?;
                self.construction
                    .add_angle_bisector(ids[0], ids[1], ids[2])
                    .map_err(geo)?
            }
            "Reflect" | "Mirror" => {
                want(2)?;
                if kind_of(&inputs[0]) != "point" {
                    return Err("only points can be reflected".into());
                }
                // In a circle, GeoGebra's reflection is the inversion.
                let circle = self
                    .construction
                    .get(ids[1])
                    .is_some_and(|o| o.kind.is_circle());
                let id = if circle {
                    self.construction.add_inversion(ids[0], ids[1])
                } else {
                    self.construction.add_reflection(ids[0], ids[1])
                }
                .map_err(geo)?;
                let expected = self.stored_position(outputs, elements, 0);
                self.accept(first, id, element);
                self.check_position(first, id, expected);
                return Ok(());
            }
            "Point" => {
                // Point(path): a point that slides along a line, segment, ray or circle.
                let near = self
                    .stored_position(outputs, elements, 0)
                    .ok_or("point on a path without stored coordinates")?;
                let id = self.construction.add_point_on(ids[0], near).map_err(geo)?;
                self.accept(first, id, element);
                return Ok(());
            }
            "Angle" if ids.len() == 2 => self
                .construction
                .add_line_angle(ids[0], ids[1])
                .map_err(geo)?,
            "Angle" => {
                want(3)?;
                self.construction
                    .add_angle(ids[0], ids[1], ids[2])
                    .map_err(geo)?
            }
            "Vector" => {
                want(2)?;
                let id = self.construction.add_segment(ids[0], ids[1]).map_err(geo)?;
                self.accept(first, id, element);
                let mut style = self
                    .construction
                    .get(id)
                    .and_then(|o| o.style.clone())
                    .unwrap_or_default();
                style.arrow = true;
                let _ = self.construction.set_style(id, Some(style));
                return Ok(());
            }
            "Locus" => {
                want(2)?;
                self.construction.add_locus(ids[0], ids[1]).map_err(geo)?
            }
            "Envelope" => {
                want(2)?;
                self.construction
                    .add_envelope(ids[0], ids[1])
                    .map_err(geo)?
            }
            "Ellipse" => {
                want(3)?;
                self.construction
                    .add_ellipse(ids[0], ids[1], ids[2])
                    .map_err(geo)?
            }
            "Hyperbola" => {
                want(3)?;
                self.construction
                    .add_hyperbola(ids[0], ids[1], ids[2])
                    .map_err(geo)?
            }
            "Parabola" => {
                want(2)?;
                self.construction
                    .add_parabola(ids[0], ids[1])
                    .map_err(geo)?
            }
            "Conic" => {
                want(5)?;
                self.construction
                    .add_conic_through(&ids[..5])
                    .map_err(geo)?
            }
            "Semicircle" => {
                want(2)?;
                self.construction
                    .add_semicircle(ids[0], ids[1])
                    .map_err(geo)?
            }
            "CircleSector" => {
                want(3)?;
                self.construction
                    .add_sector(ids[0], ids[1], ids[2])
                    .map_err(geo)?
            }
            "CircleArc" => {
                want(3)?;
                self.construction
                    .add_arc(ids[0], ids[1], ids[2])
                    .map_err(geo)?
            }
            "Tangent"
                if inputs.len() == 2
                    && matches!(
                        self.construction.get(ids[0]).map(|o| &o.kind),
                        Some(ObjectKind::PointOn { curve, .. }) if *curve == ids[1]
                    ) =>
            {
                self.construction.add_tangent_at(ids[0]).map_err(geo)?
            }
            "Tangent" => {
                want(2)?;
                if kind_of(&inputs[0]) != "point" {
                    return Err("only tangents from a point to a circle are supported".into());
                }
                for (k, label) in outputs.iter().enumerate().take(2) {
                    let id = self
                        .construction
                        .add_tangent(ids[0], ids[1], k as u8)
                        .map_err(geo)?;
                    self.accept(label, id, elements.get(label.as_str()).copied());
                }
                return Ok(());
            }
            "Translate" => {
                want(2)?;
                // Only a vector given by its two end points keeps the translation live.
                let (from, to) = match self.construction.get(ids[1]).map(|o| &o.kind) {
                    Some(ObjectKind::Segment { start, end }) => (*start, *end),
                    _ => return Err("translation needs a vector between two points".into()),
                };
                self.construction
                    .add_translation(ids[0], from, to)
                    .map_err(geo)?
            }
            "TriangleCenter" => {
                want(4)?;
                let centre = match inputs[3].trim() {
                    "1" => CentreKind::Incentre,
                    "2" => CentreKind::Centroid,
                    "3" => CentreKind::Circumcentre,
                    "4" => CentreKind::Orthocentre,
                    other => {
                        return Err(format!("triangle centre number {other} is not supported"))
                    }
                };
                self.construction
                    .add_triangle_centre(ids[0], ids[1], ids[2], centre)
                    .map_err(geo)?
            }
            "Polar" => {
                want(2)?;
                self.construction
                    .add_conic_polar(ids[0], ids[1])
                    .map_err(geo)?
            }
            "Distance" | "Length" | "Perimeter" | "Area" | "Radius" | "Slope" => {
                let quantity = match name {
                    "Distance" => Quantity::Distance,
                    "Length" => Quantity::Length,
                    "Perimeter" => Quantity::Perimeter,
                    "Area" => Quantity::Area,
                    "Radius" => Quantity::Radius,
                    _ => Quantity::Slope,
                };
                self.construction
                    .add_measure(quantity, ids.clone())
                    .map_err(geo)?
            }
            "Rotate" => {
                want(3)?;
                let degrees = parse_angle(&inputs[1])
                    .or_else(|| {
                        elements
                            .get(inputs[1].as_str())
                            .copied()
                            .and_then(element_value)
                            .map(f64::to_degrees)
                    })
                    .ok_or("rotation angle is not a plain number")?;
                let (point, center) = (self.id_of(&inputs[0])?, self.id_of(&inputs[2])?);
                let id = self
                    .construction
                    .add_rotation(point, center, degrees)
                    .map_err(geo)?;
                let expected = self.stored_position(outputs, elements, 0);
                self.accept(first, id, element);
                self.check_position(first, id, expected);
                return Ok(());
            }
            "Dilate" => {
                want(3)?;
                let factor: f64 = inputs[1]
                    .trim()
                    .parse()
                    .ok()
                    .or_else(|| {
                        elements
                            .get(inputs[1].as_str())
                            .copied()
                            .and_then(element_value)
                    })
                    .ok_or("dilation factor is not a plain number")?;
                let (point, center) = (self.id_of(&inputs[0])?, self.id_of(&inputs[2])?);
                let id = self
                    .construction
                    .add_dilation(point, center, factor)
                    .map_err(geo)?;
                let expected = self.stored_position(outputs, elements, 0);
                self.accept(first, id, element);
                self.check_position(first, id, expected);
                return Ok(());
            }
            "Intersect" | "Intersection" | "IntersectPath" if inputs.len() >= 2 => {
                let ids = [self.id_of(&inputs[0])?, self.id_of(&inputs[1])?];
                if ids.iter().any(|id| self.is_function(*id)) {
                    return self.meetings_of_graph(ids, outputs, elements);
                }
                // A circle can meet a line twice; GeoGebra then lists both points as outputs.
                let numbered = inputs
                    .get(2)
                    .and_then(|n| n.trim().parse::<u8>().ok())
                    .map(|n| n.saturating_sub(1).min(1));
                for (slot, label) in outputs.iter().enumerate().take(2) {
                    let expected = self.stored_position(outputs, elements, slot);
                    let mut chosen = None;
                    for index in 0..=1u8 {
                        if let Ok(id) = self.construction.add_intersection(ids[0], ids[1], index) {
                            let matches = match (expected, self.construction.point_position(id)) {
                                (Some(e), Some(a)) => {
                                    e.distance(a) <= POSITION_TOLERANCE * e.length().max(1.0)
                                }
                                _ => numbered.unwrap_or(slot as u8) == index,
                            };
                            if matches {
                                chosen = Some(id);
                                break;
                            }
                            let _ = self.construction.remove_object(id);
                        }
                    }
                    match chosen {
                        Some(id) => self.accept(label, id, elements.get(label.as_str()).copied()),
                        None if slot == 0 => {
                            return Err(
                                "the intersection does not exist with the imported geometry".into(),
                            )
                        }
                        None => {
                            self.total += 1;
                            self.failed
                                .insert(label.clone(), "intersection does not exist".into());
                            self.note(
                                Severity::Unsupported,
                                Some(label),
                                "the second intersection does not exist with the imported geometry",
                            );
                        }
                    }
                }
                return Ok(());
            }
            "Polygon"
                if inputs.len() >= 3
                    && inputs
                        .iter()
                        .all(|l| kind_of(l) == "point" || self.ids.contains_key(l)) =>
            {
                let id = self.construction.add_polygon(&ids).map_err(geo)?;
                self.accept(first, id, element);
                // Remaining outputs are the polygon's side segments, in vertex order.
                for (k, label) in outputs.iter().enumerate().skip(1) {
                    let (a, b) = (ids[(k - 1) % ids.len()], ids[k % ids.len()]);
                    match self.construction.add_segment(a, b) {
                        Ok(segment) => {
                            self.accept(label, segment, elements.get(label.as_str()).copied())
                        }
                        Err(error) => {
                            self.total += 1;
                            self.failed.insert(label.clone(), error.to_string());
                            self.note(Severity::Unsupported, Some(label), error.to_string());
                        }
                    }
                }
                return Ok(());
            }
            other => return Err(format!("the {other} command is not supported yet")),
        };
        self.accept(first, id, element);
        if outputs.len() > 1 {
            for label in &outputs[1..] {
                self.total += 1;
                self.failed
                    .insert(label.clone(), "extra output of a command".into());
                self.note(
                    Severity::Unsupported,
                    Some(label),
                    format!("extra output of {name} is not imported"),
                );
            }
        }
        Ok(())
    }

    fn finish(mut self, file_name: Option<&str>) -> Imported {
        let skipped = self.total.saturating_sub(self.imported);
        self.construction.metadata.source = Some(ImportSource {
            format: "geogebra".into(),
            format_version: self.version.clone(),
            file_name: file_name.map(|n| n.chars().take(256).collect()),
            skipped: std::mem::take(&mut self.skipped),
        });
        Imported {
            report: ImportReport {
                format: "GeoGebra".into(),
                format_version: self.version,
                total: self.total,
                imported: self.imported,
                skipped,
                diagnostics: self.diagnostics,
            },
            construction: self.construction,
        }
    }
}

/// `(a, b, c)` of a line element's `<coords x y z/>`, meaning ax + by + c = 0.
fn line_coords(node: Node) -> Option<(f64, f64, f64)> {
    let coords = node
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "coords")?;
    let value = |name: &str| coords.attribute(name)?.parse::<f64>().ok();
    let (a, b, c) = (value("x")?, value("y")?, value("z")?);
    ((a != 0.0 || b != 0.0) && [a, b, c].iter().all(|v| v.is_finite())).then_some((a, b, c))
}

/// `Name[arg, arg]` split into the name and its top-level arguments.
fn split_inline(text: &str) -> Option<(String, Vec<String>)> {
    let open = text.find('[')?;
    let inner = text.strip_suffix(']')?.get(open + 1..)?;
    let (mut depth, mut start, mut args) = (0usize, 0usize, Vec::new());
    for (i, c) in inner.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                args.push(inner[start..i].trim().to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim().to_string());
    let name = text[..open].trim();
    (!name.is_empty() && name.chars().all(char::is_alphanumeric) && depth == 0)
        .then(|| (name.to_string(), args))
}

/// Position of a point element from its homogeneous `<coords x y z>`, or `None` for points at infinity.
/// The `x`, `y` of an element's `<coords>` (a vector has no `z` weight).
fn point_coords_free(node: Node) -> Option<(f64, f64)> {
    let coords = node
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "coords")?;
    let number = |name: &str| coords.attribute(name)?.parse::<f64>().ok();
    let (x, y) = (number("x")?, number("y")?);
    (x.is_finite()
        && y.is_finite()
        && x.abs() <= MAX_ABS_COORDINATE
        && y.abs() <= MAX_ABS_COORDINATE)
        .then_some((x, y))
}

/// The `<startPoint x y>` of a vector, if it has one.
fn start_point(node: Node) -> Option<(f64, f64)> {
    let start = node
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "startPoint")?;
    let number = |name: &str| start.attribute(name)?.parse::<f64>().ok();
    let z = number("z").unwrap_or(1.0);
    (z != 0.0).then(|| {
        (
            number("x").unwrap_or(0.0) / z,
            number("y").unwrap_or(0.0) / z,
        )
    })
}

fn point_coords(node: Node) -> Option<Vec2> {
    let coords = node
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "coords")?;
    let number = |name: &str, default: f64| {
        coords
            .attribute(name)
            .map_or(Some(default), |v| v.parse::<f64>().ok())
    };
    let (x, y, z) = (number("x", 0.0)?, number("y", 0.0)?, number("z", 1.0)?);
    if z == 0.0 {
        return None;
    }
    let position = Vec2::new(x / z, y / z);
    (position.is_finite()
        && position.x.abs() <= MAX_ABS_COORDINATE
        && position.y.abs() <= MAX_ABS_COORDINATE)
        .then_some(position)
}

/// A rotation angle written as `30°` (degrees) or as a bare number or `1.5708 rad` (radians, as GeoGebra reads it).
fn parse_angle(text: &str) -> Option<f64> {
    let text = text.trim();
    if let Some(number) = text.strip_suffix('°') {
        return number.trim().parse().ok();
    }
    let radians = text.strip_suffix("rad").unwrap_or(text).trim();
    radians.parse::<f64>().ok().map(f64::to_degrees)
}

/// The value stored in a `numeric` or `angle` element (`<value val=".."/>`), if any.
fn element_value(element: Node) -> Option<f64> {
    element
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "value")?
        .attribute("val")?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pnm_core::ObjectKind;

    const TRIANGLE: &str = include_str!("../tests/fixtures/triangle.xml");

    #[test]
    fn imports_a_triangle_with_circumcircle_and_reports_the_rest() {
        let result = import(TRIANGLE, Some("triangle.ggb")).unwrap();
        let c = &result.construction;
        assert!(c.validate().is_ok());
        // A, B, C, segments f g h, midpoint M, circle k, line parallel p.
        assert!(c
            .objects
            .iter()
            .any(|o| o.label.as_deref() == Some("M")
                && matches!(o.kind, ObjectKind::Midpoint { .. })));
        assert!(c
            .objects
            .iter()
            .any(|o| matches!(o.kind, ObjectKind::CircleThroughThree { .. })));
        assert!(c
            .objects
            .iter()
            .any(|o| matches!(o.kind, ObjectKind::Parallel { .. })));
        assert_eq!(result.report.skipped, 2, "{:#?}", result.report);
        let dependants: Vec<_> = result
            .report
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .collect();
        assert!(
            dependants.iter().any(|d| d.label.as_deref() == Some("a")),
            "{dependants:#?}"
        );
        assert!(dependants
            .iter()
            .any(|d| d.label.as_deref() == Some("E") && d.message.contains("not imported")));
        let source = c.metadata.source.as_ref().unwrap();
        assert_eq!(source.skipped.len(), 2);
        assert!(source.skipped[0].xml.contains("<command"));
    }

    #[test]
    fn imported_document_round_trips_through_native_json() {
        let result = import(TRIANGLE, None).unwrap();
        let again = Construction::from_json(&result.construction.to_json().unwrap()).unwrap();
        assert_eq!(result.construction, again);
    }

    #[test]
    fn intersection_index_follows_stored_position() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="O"><coords x="0" y="0" z="1"/></element>
          <element type="point" label="R"><coords x="2" y="0" z="1"/></element>
          <command name="Circle"><input a0="O" a1="R"/><output a0="c"/></command>
          <element type="conic" label="c"/>
          <element type="point" label="P"><coords x="-1" y="0" z="1"/></element>
          <element type="point" label="Q"><coords x="1" y="0" z="1"/></element>
          <command name="Line"><input a0="P" a1="Q"/><output a0="l"/></command>
          <element type="line" label="l"/>
          <command name="Intersect"><input a0="c" a1="l" a2="1"/><output a0="X"/></command>
          <element type="point" label="X"><coords x="2" y="0" z="1"/></element>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        let x = r
            .construction
            .objects
            .iter()
            .find(|o| o.label.as_deref() == Some("X"))
            .unwrap_or_else(|| panic!("{:#?}", r.report));
        assert_eq!(r.construction.point_position(x.id).unwrap().x.round(), 2.0);
        assert_eq!(r.report.skipped, 0);
    }

    #[test]
    fn rejects_other_xml_malformed_xml_and_dtds() {
        assert_eq!(
            import("<svg/>", None).unwrap_err(),
            ImportError::NotGeoGebra
        );
        assert!(matches!(
            import("<geogebra", None),
            Err(ImportError::NotXml(_))
        ));
        let bomb =
            r#"<!DOCTYPE geogebra [<!ENTITY a "aaaa">]><geogebra><construction/></geogebra>"#;
        assert!(matches!(import(bomb, None), Err(ImportError::NotXml(_))));
    }

    #[test]
    fn imports_free_vectors_and_angles_between_lines() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="vector" label="u"><coords x="3" y="2" z="0"/></element>
          <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
          <element type="point" label="B"><coords x="1" y="0" z="1"/></element>
          <element type="point" label="C"><coords x="0" y="1" z="1"/></element>
          <command name="Line"><input a0="A" a1="B"/><output a0="f"/></command>
          <element type="line" label="f"/>
          <command name="Line"><input a0="A" a1="C"/><output a0="g"/></command>
          <element type="line" label="g"/>
          <command name="Angle"><input a0="f" a1="g"/><output a0="alpha"/></command>
          <element type="angle" label="alpha"/>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        assert_eq!(r.report.skipped, 0, "{:#?}", r.report);
        assert!(r
            .construction
            .objects()
            .iter()
            .any(|o| matches!(o.kind, pnm_core::ObjectKind::LineAngle { .. })));
        assert!(r
            .construction
            .objects()
            .iter()
            .any(|o| o.style.as_ref().is_some_and(|s| s.arrow)));
    }

    #[test]
    fn points_at_infinity_and_unknown_commands_are_reported_not_dropped() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="A"><coords x="1" y="1" z="0"/></element>
          <element type="point" label="B"><coords x="1" y="1" z="1"/></element>
          <command name="Tangent"><input a0="B" a1="c"/><output a0="t"/></command>
          <element type="line" label="t"/>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        assert_eq!(
            (r.report.total, r.report.imported, r.report.skipped),
            (3, 1, 2)
        );
    }

    #[test]
    fn imports_tangents_fixed_radius_circles_and_hidden_objects() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="O"><coords x="0" y="0" z="1"/></element>
          <command name="Circle"><input a0="O" a1="3"/><output a0="c"/></command>
          <element type="conic" label="c"/>
          <element type="point" label="P"><show object="false" label="true"/><coords x="5" y="0" z="1"/></element>
          <command name="Tangent"><input a0="P" a1="c"/><output a0="t" a1="u"/></command>
          <element type="line" label="t"/><element type="line" label="u"/>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        assert_eq!(
            (r.report.total, r.report.imported, r.report.skipped),
            (5, 5, 0),
            "{:#?}",
            r.report
        );
        let p = r
            .construction
            .objects
            .iter()
            .find(|o| o.label.as_deref() == Some("P"))
            .unwrap();
        assert!(p.hidden);
        assert_eq!(r.construction.straight_geometries().len(), 2);
    }

    #[test]
    fn imports_vectors_and_angles() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="A"><coords x="1" y="0" z="1"/></element>
          <element type="point" label="B"><coords x="0" y="0" z="1"/></element>
          <element type="point" label="C"><coords x="0" y="1" z="1"/></element>
          <command name="Vector"><input a0="B" a1="C"/><output a0="v"/></command>
          <element type="vector" label="v"/>
          <command name="Angle"><input a0="A" a1="B" a2="C"/><output a0="alpha"/></command>
          <element type="angle" label="alpha"><value val="1.5707963267948966"/></element>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        assert_eq!(r.report.skipped, 0, "{:?}", r.report.diagnostics);
        let find = |l: &str| {
            r.construction
                .objects
                .iter()
                .find(|o| o.label.as_deref() == Some(l))
                .unwrap()
        };
        assert!(find("v").style.as_ref().is_some_and(|s| s.arrow));
        assert!(matches!(
            find("alpha").kind,
            pnm_core::ObjectKind::Angle { .. }
        ));
    }

    #[test]
    fn imports_locus_and_envelope() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
          <element type="point" label="B"><coords x="5" y="0" z="1"/></element>
          <command name="Circle"><input a0="A" a1="B"/><output a0="c"/></command>
          <element type="conic" label="c"><matrix A0="1" A1="1" A2="-25" A3="0" A4="0" A5="0"/></element>
          <element type="point" label="F"><coords x="2" y="0" z="1"/></element>
          <command name="Point"><input a0="c"/><output a0="D"/></command>
          <element type="point" label="D"><coords x="0" y="5" z="1"/></element>
          <command name="LineBisector"><input a0="F" a1="D"/><output a0="f"/></command>
          <element type="line" label="f"><coords x="0" y="1" z="0"/></element>
          <command name="Midpoint"><input a0="F" a1="D"/><output a0="M"/></command>
          <element type="point" label="M"><coords x="1" y="2.5" z="1"/></element>
          <command name="Locus"><input a0="M" a1="D"/><output a0="loc"/></command>
          <element type="locus" label="loc"/>
          <command name="Envelope"><input a0="f" a1="D"/><output a0="env"/></command>
          <element type="implicitpoly" label="env"/>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        let has = |name: &str| {
            r.construction
                .objects
                .iter()
                .any(|o| o.label.as_deref() == Some(name))
        };
        assert!(has("loc") && has("env"), "{:?}", r.report.diagnostics);
        assert_eq!(r.report.skipped, 0, "{:?}", r.report.diagnostics);
    }

    #[test]
    fn imports_a_free_equation_as_a_live_curve() {
        let xml = r#"<geogebra format="5.0"><construction>
          <expression label="a" exp="x^2 + y^2 = 1"/>
          <element type="implicitpoly" label="a"/>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        assert!(
            matches!(r.construction.objects[0].kind, ObjectKind::Implicit { .. }),
            "{:?}",
            r.report.diagnostics
        );
    }

    #[test]
    fn imports_dash_thickness_size_and_light_colours() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="A"><coords x="0" y="0" z="1"/><pointSize val="7"/><objColor r="255" g="136" b="0" alpha="0"/></element>
          <element type="point" label="B"><coords x="2" y="0" z="1"/><objColor r="20" g="20" b="20" alpha="0"/></element>
          <command name="Segment"><input a0="A" a1="B"/><output a0="f"/></command>
          <element type="segment" label="f"><lineStyle thickness="8" type="15" typeHidden="1" opacity="178"/></element>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        let find = |l: &str| {
            r.construction
                .objects
                .iter()
                .find(|o| o.label.as_deref() == Some(l))
                .unwrap()
        };
        let a = find("A").style.clone().unwrap();
        assert_eq!(a.color.as_deref(), Some("#ff8800"));
        assert!(a.point_size.is_some());
        assert!(find("B").style.is_none());
        let f = find("f").style.clone().unwrap();
        assert_eq!(f.dash, Dash::Dashed);
        assert!((f.width.unwrap() - 2.72).abs() < 1e-9);
        assert!(r
            .report
            .diagnostics
            .iter()
            .any(|d| d.label.as_deref() == Some("B") && d.message.contains("dark colour")));
    }

    #[test]
    fn imports_points_on_paths_arcs_functions_and_aliases() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="O"><coords x="0" y="0" z="1"/></element>
          <element type="point" label="R"><coords x="2" y="0" z="1"/></element>
          <command name="Circle"><input a0="O" a1="R"/><output a0="c"/></command>
          <element type="conic" label="c"/>
          <command name="Point"><input a0="c"/><output a0="P"/></command>
          <element type="point" label="P"><coords x="0" y="2" z="1"/></element>
          <command name="Semicircle"><input a0="O" a1="R"/><output a0="s"/></command>
          <element type="conicpart" label="s"/>
          <command name="CircleSector"><input a0="O" a1="R" a2="P"/><output a0="w"/></command>
          <element type="conicpart" label="w"/>
          <command name="OrthogonalLine"><input a0="P" a1="f"/><output a0="g"/></command>
          <command name="Line"><input a0="O" a1="R"/><output a0="f"/></command>
          <element type="line" label="f"/>
          <expression label="h" exp="h(x) = x^2 - 1"/>
          <element type="function" label="h"/>
          <expression label="k" exp="k(x) = a x"/>
          <element type="function" label="k"/>
          <element type="point3d" label="Q"><coords x="1" y="2" z="3" w="1"/></element>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        let find = |l: &str| {
            r.construction
                .objects
                .iter()
                .find(|o| o.label.as_deref() == Some(l))
        };
        assert!(matches!(
            find("P").unwrap().kind,
            ObjectKind::PointOn { .. }
        ));
        assert!(matches!(
            find("s").unwrap().kind,
            ObjectKind::Semicircle { .. }
        ));
        assert!(matches!(find("w").unwrap().kind, ObjectKind::Sector { .. }));
        assert!(matches!(
            find("h").unwrap().kind,
            ObjectKind::Function { .. }
        ));
        let skipped: Vec<_> = r
            .report
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Unsupported)
            .map(|d| d.label.clone().unwrap())
            .collect();
        // `g` refers to `f` defined later in this file, `k` uses an unknown name; `Q` is 3D.
        assert_eq!(skipped, ["g", "k"], "{:#?}", r.report);
        assert_eq!(
            r.construction.space.items.len(),
            1,
            "the 3D point goes to the 3D view"
        );
    }

    #[test]
    fn imports_inline_commands_axes_compass_and_two_output_intersections() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
          <element type="point" label="B"><coords x="3" y="0" z="1"/></element>
          <element type="point" label="C"><coords x="0" y="1" z="1"/></element>
          <command name="Circle"><input a0="A" a1="B"/><output a0="c"/></command>
          <element type="conic" label="c"/>
          <command name="Circle"><input a0="C" a1="Segment[A, B]"/><output a0="d"/></command>
          <element type="conic" label="d"/>
          <command name="Intersect"><input a0="c" a1="xAxis"/><output a0="P" a1="Q"/></command>
          <element type="point" label="P"><coords x="-3" y="0" z="1"/></element>
          <element type="point" label="Q"><coords x="3" y="0" z="1"/></element>
          <element type="line" label="free"><coords x="1" y="1" z="-2"/></element>
        </construction></geogebra>"#;
        let r = import(xml, None).unwrap();
        assert_eq!(
            (r.report.total, r.report.imported, r.report.skipped),
            (8, 8, 0),
            "{:#?}",
            r.report
        );
        let find = |l: &str| {
            r.construction
                .objects
                .iter()
                .find(|o| o.label.as_deref() == Some(l))
                .unwrap()
        };
        assert!(matches!(find("d").kind, ObjectKind::CircleCompass { .. }));
        let (p, q) = (
            r.construction.point_position(find("P").id).unwrap(),
            r.construction.point_position(find("Q").id).unwrap(),
        );
        assert!(
            p.x < 0.0 && q.x > 0.0,
            "each output maps to the solution matching its stored coordinates"
        );
        assert!(find("xAxis").hidden, "built-in axes are hidden helpers");
        assert!(r.construction.validate().is_ok());
    }

    #[test]
    fn angle_parsing() {
        assert_eq!(parse_angle("30°"), Some(30.0));
        assert!(
            (parse_angle("3.141592653589793").unwrap() - 180.0).abs() < 1e-9,
            "bare numbers are radians"
        );
        assert!((parse_angle("3.141592653589793 rad").unwrap() - 180.0).abs() < 1e-9);
        assert_eq!(parse_angle("a"), None);
    }

    #[test]
    fn imports_conics_from_matrices_and_five_points() {
        let xml = r#"<geogebra format="5.0"><construction>
          <element type="point" label="A"><coords x="5" y="0" z="1"/></element>
          <element type="point" label="B"><coords x="0" y="4" z="1"/></element>
          <element type="point" label="C"><coords x="-5" y="0" z="1"/></element>
          <element type="point" label="D"><coords x="0" y="-4" z="1"/></element>
          <element type="point" label="E"><coords x="3" y="3.2" z="1"/></element>
          <command name="Conic"><input a0="A" a1="B" a2="C" a3="D" a4="E"/><output a0="c"/></command>
          <element type="conic" label="c"/>
          <element type="conic" label="h"><matrix A0="1" A1="-1" A2="-1" A3="0" A4="0" A5="0"/></element>
          <element type="conic" label="bad"><matrix A0="1" A1="1" A2="1" A3="0" A4="0" A5="0"/></element>
        </construction></geogebra>"#;
        let result = import(xml, None).unwrap();
        assert!(result.construction.validate().is_ok());
        assert_eq!(result.report.skipped, 1, "{:#?}", result.report);
        assert_eq!(
            result
                .construction
                .objects
                .iter()
                .filter(|o| o.kind.is_conic())
                .count(),
            2
        );
    }
}

#[cfg(test)]
mod live_space_tests {
    use super::*;
    use pnm_core::space::{ItemKind, Vec3};

    const XML: &str = r#"<geogebra format="5.0"><construction>
<element type="numeric" label="t"><value val="0.5"/><slider min="0" max="1"/></element>
<element type="point3d" label="A"><show object="true" label="true"/><coords x="0" y="0" z="0" w="1"/></element>
<element type="point3d" label="B"><show object="true" label="true"/><coords x="4" y="0" z="0" w="1"/></element>
<expression label="D" exp="(t * B) + ((1 - t) * A) + (0, 0, t)" type="point" />
<element type="point3d" label="D"><show object="true" label="true"/><trace val="true"/><coords x="2" y="0" z="0.5" w="1"/></element>
</construction></geogebra>"#;

    #[test]
    fn a_slider_keeps_its_step() {
        let slider = |value: &str, step: &str| {
            let xml = format!(
                r#"<geogebra format="5.0"><construction>
<element type="numeric" label="n"><value val="{value}"/><slider min="1" max="10"/>{step}</element>
</construction></geogebra>"#
            );
            let read = import(&xml, None).unwrap();
            let notes = read.report.diagnostics.len();
            (read.construction.parameters[0].clone(), notes)
        };
        let (n, notes) = slider("3", r#"<animation step="1" type="0" playing="false"/>"#);
        assert_eq!((n.value, n.step, notes), (3.0, Some(1.0), 1));
        // Without a step GeoGebra chooses one by the zoom, as PnM does by the range.
        let (n, notes) = slider("3", r#"<animation type="0" playing="false"/>"#);
        assert_eq!((n.value, n.step, notes), (3.0, None, 1));
        // The figure stays as it was where the slider had been set between two steps, or has no such step here.
        for step in ["1", "0", "2k", "NaN"] {
            let (n, notes) = slider("3.5", &format!(r#"<animation step="{step}"/>"#));
            assert_eq!((n.value, n.step, notes), (3.5, None, 2), "{step}");
        }
    }

    #[test]
    fn cylinders_and_cones_import_as_solids() {
        let round = |command: &str, inputs: &str| {
            let xml = format!(
                r#"<geogebra format="5.0"><construction>
<element type="numeric" label="r"><value val="2"/><slider min="1" max="4"/></element>
<element type="point3d" label="A"><show object="true" label="true"/><coords x="0" y="0" z="0" w="1"/></element>
<element type="point3d" label="B"><show object="true" label="true"/><coords x="0" y="0" z="5" w="1"/></element>
<element type="conic" label="k"><matrix A0="1" A1="1" A2="-1" A3="0" A4="0" A5="0"/></element>
<command name="{command}"><input {inputs}/><output a0="a" a1="b" a2="c" a3="d"/></command>
<element type="quadriclimited" label="a"><show object="true" label="false"/></element>
<element type="conic3d" label="b"/><element type="conic3d" label="c"/><element type="quadricpart" label="d"/>
</construction></geogebra>"#
            );
            import(&xml, None).unwrap()
        };
        let volume = |c: &Construction| {
            let mut c = c.clone();
            let targets = vec![c.solids[2].id];
            c.add_solid(pnm_core::solid::SolidKind::Measure {
                quantity: pnm_core::solid::SolidQuantity::Volume,
                targets,
            })
            .unwrap();
            let items = c.solid_items(1.0);
            let label = items.last().unwrap().label.clone().unwrap();
            label.parse::<f64>().unwrap()
        };
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-3, "{a} is not {b}");
        let pi = std::f64::consts::PI;
        let cylinder = round("Cylinder", r#"a0="A" a1="B" a2="r""#);
        assert_eq!(cylinder.construction.solids[2].label.as_deref(), Some("a"));
        close(volume(&cylinder.construction), 20.0 * pi);
        let mut wider = cylinder.construction.clone();
        let mut r = wider.parameters[0].clone();
        r.value = 3.0;
        wider.set_parameter(r).unwrap();
        close(volume(&wider), 45.0 * pi);
        close(
            volume(&round("Cone", r#"a0="A" a1="B" a2="3""#).construction),
            15.0 * pi,
        );
        // What cannot be told by two centres and a radius is reported, with its circles and its side.
        let on_a_circle = round("Cylinder", r#"a0="k" a1="4""#);
        assert_eq!(on_a_circle.construction.solids.len(), 2);
        assert_eq!(on_a_circle.report.skipped, 4);
        let skipped = format!("{:?}", on_a_circle.report.diagnostics);
        assert!(
            skipped.contains("Cylinder on a circle is not supported"),
            "{skipped}"
        );
    }

    #[test]
    fn formula_points_import_live_and_follow_sliders() {
        let report = import(XML, Some("live.ggb")).expect("imports");
        let c = &report.construction;
        assert_eq!(c.solids.len(), 3, "{:?}", report.report.diagnostics);
        let d = c.solids[2].id;
        assert_eq!(c.solid_point(d), Some(Vec3::new(2.0, 0.0, 0.5)));
        assert_eq!(c.traced_solids(), vec![d]);
        let mut c = c.clone();
        c.set_parameter(pnm_core::Parameter {
            name: "t".into(),
            value: 1.0,
            min: 0.0,
            max: 1.0,
            step: None,
        })
        .unwrap();
        assert_eq!(c.solid_point(d), Some(Vec3::new(4.0, 0.0, 1.0)));
        assert!(c
            .solid_items(10.0)
            .iter()
            .any(|i| i.id.is_none() && matches!(i.kind, ItemKind::Polyline { .. })));
    }
}

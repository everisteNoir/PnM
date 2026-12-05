use dioxus::prelude::*;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use pnm_core::{Construction, GeometryObject, ObjectId, ObjectKind, Vec2};

const ORIGIN_X: f64 = 600.0;
const ORIGIN_Y: f64 = 380.0;
const PIXELS_PER_UNIT: f64 = 52.0;
const GRID_STEP: f64 = 52.0;
const CANVAS_WIDTH: usize = 1200;
const CANVAS_HEIGHT: usize = 760;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Point,
    Line,
    Circle,
}

impl Tool {
    fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Point => "Point",
            Self::Line => "Line",
            Self::Circle => "Circle",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Select => "Select or drag a point",
            Self::Point => "Click the canvas to add a point",
            Self::Line => "Select two points to construct a line",
            Self::Circle => "Select a centre and a point on the circle",
        }
    }
}

struct AppState {
    construction: Construction,
    selected: Option<ObjectId>,
    tool: Tool,
    line_anchor: Option<ObjectId>,
    circle_anchor: Option<ObjectId>,
    dragging: Option<ObjectId>,
    undo: Vec<Construction>,
    redo: Vec<Construction>,
    dark: bool,
    filename: String,
    status: String,
}

impl AppState {
    fn new() -> Self {
        Self {
            construction: sample_construction(),
            selected: None,
            tool: Tool::Select,
            line_anchor: None,
            circle_anchor: None,
            dragging: None,
            undo: Vec::new(),
            redo: Vec::new(),
            dark: false,
            filename: "untitled.pnm.json".to_string(),
            status: "Ready · Select a tool to begin".to_string(),
        }
    }

    fn checkpoint(&mut self) {
        self.undo.push(self.construction.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
        self.line_anchor = None;
        self.circle_anchor = None;
        self.dragging = None;
        self.status = tool.hint().to_string();
    }
}

fn sample_construction() -> Construction {
    let mut construction = Construction::new();
    let a = construction.add_point(Vec2::new(-3.0, -1.0)).expect("sample point");
    let b = construction.add_point(Vec2::new(2.6, -1.0)).expect("sample point");
    let c = construction.add_point(Vec2::new(-0.2, 3.2)).expect("sample point");
    construction.add_line(a, b).expect("sample line");
    construction.add_circle(a, c).expect("sample circle");
    construction.add_line(b, c).expect("sample line");
    construction
}

#[component]
pub fn App() -> Element {
    let state = use_signal(AppState::new);
    let snapshot = state.read().construction.clone();
    let selected = state.read().selected;
    let tool = state.read().tool;
    let dark = state.read().dark;
    let filename = state.read().filename.clone();
    let status = state.read().status.clone();
    let undo_enabled = !state.read().undo.is_empty();
    let redo_enabled = !state.read().redo.is_empty();
    let object_count = snapshot.object_count();
    let project_url = data_url("application/json", &snapshot.to_json().unwrap_or_default());
    let svg_url = data_url("image/svg+xml", &export_svg(&snapshot));

    rsx! {
        document::Stylesheet { href: asset!("/assets/main.css") }
        div {
            class: if dark { "app-shell dark" } else { "app-shell" },
            header {
                class: "topbar",
                div { class: "brand-lockup",
                    div { class: "brand-mark", "Pn" }
                    div { class: "brand-copy",
                        strong { "Punctum et Motus" }
                        span { "POINT AND MOTION" }
                    }
                }
                div { class: "document-name", "{filename}" }
                div { class: "top-actions",
                    label { class: "action-button", r#for: "open-project", "Open" }
                    input {
                        id: "open-project",
                        class: "hidden-file-input",
                        r#type: "file",
                        accept: ".pnm.json,application/json,.json",
                        onchange: move |event| async move {
                            for file in event.files() {
                                let file_name = file.name();
                                match file.read_string().await {
                                    Ok(source) => match Construction::from_json(&source) {
                                        Ok(loaded) => {
                                            let mut current = state.write();
                                            current.construction = loaded;
                                            current.filename = file_name;
                                            current.selected = None;
                                            current.line_anchor = None;
                                            current.circle_anchor = None;
                                            current.dragging = None;
                                            current.undo.clear();
                                            current.redo.clear();
                                            current.status = "Project opened successfully".to_string();
                                        }
                                        Err(error) => {
                                            state.write().status = format!("Could not open project: {error}");
                                        }
                                    },
                                    Err(error) => {
                                        state.write().status = format!("Could not read file: {error}");
                                    }
                                }
                                break;
                            }
                        }
                    }
                    button {
                        class: "action-button",
                        onclick: move |_| new_project(state),
                        "New"
                    }
                    a {
                        class: "action-button primary",
                        href: "{project_url}",
                        download: "{filename}",
                        "Save project"
                    }
                    a {
                        class: "action-button",
                        href: "{svg_url}",
                        download: "construction.svg",
                        "Export SVG"
                    }
                    button {
                        class: "icon-button",
                        title: "Undo",
                        disabled: !undo_enabled,
                        onclick: move |_| undo(state),
                        "↶"
                    }
                    button {
                        class: "icon-button",
                        title: "Redo",
                        disabled: !redo_enabled,
                        onclick: move |_| redo(state),
                        "↷"
                    }
                    button {
                        class: "icon-button",
                        title: "Toggle appearance",
                        onclick: move |_| {
                            let mut current = state.write();
                            current.dark = !current.dark;
                        },
                        if dark { "☼" } else { "◐" }
                    }
                }
            }

            main {
                class: "workspace",
                aside {
                    class: "tool-rail",
                    div { class: "rail-caption", "TOOLS" }
                    button {
                        class: if tool == Tool::Select { "tool-button active" } else { "tool-button" },
                        title: "Select / Move (V)",
                        onclick: move |_| state.write().set_tool(Tool::Select),
                        span { class: "tool-glyph cursor-glyph", "↖" }
                        span { "Select" }
                    }
                    button {
                        class: if tool == Tool::Point { "tool-button active" } else { "tool-button" },
                        title: "Point (P)",
                        onclick: move |_| state.write().set_tool(Tool::Point),
                        span { class: "tool-glyph", "•" }
                        span { "Point" }
                    }
                    button {
                        class: if tool == Tool::Line { "tool-button active" } else { "tool-button" },
                        title: "Line (L)",
                        onclick: move |_| state.write().set_tool(Tool::Line),
                        span { class: "tool-glyph", "／" }
                        span { "Line" }
                    }
                    button {
                        class: if tool == Tool::Circle { "tool-button active" } else { "tool-button" },
                        title: "Circle (C)",
                        onclick: move |_| state.write().set_tool(Tool::Circle),
                        span { class: "tool-glyph", "◯" }
                        span { "Circle" }
                    }
                    div { class: "rail-spacer" }
                    button {
                        class: "tool-button quiet",
                        title: "Delete selected object",
                        disabled: selected.is_none(),
                        onclick: move |_| delete_selected(state),
                        span { class: "tool-glyph", "⌫" }
                        span { "Delete" }
                    }
                }

                section {
                    class: "canvas-column",
                    div { class: "canvas-toolbar",
                        div { class: "breadcrumbs",
                            span { "Workspace" }
                            span { class: "crumb-separator", "/" }
                            strong { "Construction" }
                        }
                        div { class: "canvas-hint", "{tool.hint()}" }
                    }
                    div { class: "canvas-wrap",
                        svg {
                            id: "pnm-canvas",
                            class: "geometry-canvas",
                            xmlns: "http://www.w3.org/2000/svg",
                            view_box: "0 0 1200 760",
                            preserve_aspect_ratio: "xMidYMid meet",
                            onmousedown: move |event| {
                                let point = event.data.element_coordinates();
                                if let Some((x, y)) = element_to_canvas(point.x, point.y) {
                                    handle_pointer_down(state, x, y);
                                }
                            },
                            onmousemove: move |event| {
                                if state.read().dragging.is_some() {
                                    let point = event.data.element_coordinates();
                                    if let Some((x, y)) = element_to_canvas(point.x, point.y) {
                                        handle_pointer_move(state, x, y);
                                    }
                                }
                            },
                            onmouseup: move |_| state.write().dragging = None,
                            onmouseleave: move |_| state.write().dragging = None,
                            rect { x: "0", y: "0", width: "100%", height: "100%", class: "canvas-background" }
                            for x in (0..=CANVAS_WIDTH).step_by(GRID_STEP as usize) {
                                line { x1: "{x}", y1: "0", x2: "{x}", y2: "{CANVAS_HEIGHT}", class: "grid-line" }
                            }
                            for y in (0..=CANVAS_HEIGHT).step_by(GRID_STEP as usize) {
                                line { x1: "0", y1: "{y}", x2: "{CANVAS_WIDTH}", y2: "{y}", class: "grid-line" }
                            }
                            line { x1: "0", y1: "{ORIGIN_Y}", x2: "{CANVAS_WIDTH}", y2: "{ORIGIN_Y}", class: "axis-line" }
                            line { x1: "{ORIGIN_X}", y1: "0", x2: "{ORIGIN_X}", y2: "{CANVAS_HEIGHT}", class: "axis-line" }
                            text { x: "{CANVAS_WIDTH - 18}", y: "{ORIGIN_Y - 12.0}", class: "axis-label", "x" }
                            text { x: "{ORIGIN_X + 12.0}", y: "18", class: "axis-label", "y" }
                            circle { cx: "{ORIGIN_X}", cy: "{ORIGIN_Y}", r: "2.5", class: "origin-dot" }
                            for object in snapshot.objects() {
                                GeometryShape {
                                    key: "{object.id.0}",
                                    object: object.clone(),
                                    first_point: match &object.kind {
                                        ObjectKind::Line { start, .. } => snapshot.point_position(*start),
                                        ObjectKind::Circle { center, .. } => snapshot.point_position(*center),
                                        ObjectKind::Point { .. } => None,
                                    },
                                    second_point: match &object.kind {
                                        ObjectKind::Line { end, .. } => snapshot.point_position(*end),
                                        ObjectKind::Circle { through, .. } => snapshot.point_position(*through),
                                        ObjectKind::Point { .. } => None,
                                    },
                                    selected: selected == Some(object.id),
                                }
                            }
                        }
                        div { class: "canvas-watermark", "PnM · 2D CONSTRUCTION" }
                    }
                    footer { class: "statusbar",
                        span { class: "status-indicator" }
                        span { "{status}" }
                        span { class: "status-spacer" }
                        span { "{object_count} objects" }
                        span { class: "status-divider", "·" }
                        span { "{tool.label()} tool" }
                    }
                }

                aside {
                    class: "inspector",
                    div { class: "inspector-section",
                        div { class: "panel-heading",
                            strong { "Construction" }
                            span { class: "count-pill", "{object_count}" }
                        }
                        div { class: "object-list",
                            if object_count == 0 {
                                div { class: "empty-list", "No objects yet" }
                            }
                            for object in snapshot.objects() {
                                ObjectRow {
                                    object: object.clone(),
                                    selected: selected == Some(object.id),
                                    on_select: move |id| state.write().selected = Some(id),
                                }
                            }
                        }
                    }
                    div { class: "inspector-section properties-section",
                        div { class: "panel-heading", strong { "Properties" } }
                        if let Some(id) = selected {
                            if let Some(object) = snapshot.get(id) {
                                div { class: "property-card",
                                    div { class: "property-type", "{object_name(object)}" }
                                    div { class: "property-row",
                                        span { "Object ID" }
                                        strong { "{id.0}" }
                                    }
                                    if let Some(position) = snapshot.point_position(id) {
                                        div { class: "property-row",
                                            span { "x coordinate" }
                                            strong { "{position.x:.3}" }
                                        }
                                        div { class: "property-row",
                                            span { "y coordinate" }
                                            strong { "{position.y:.3}" }
                                        }
                                    }
                                    if let ObjectKind::Line { start, end } = &object.kind {
                                        div { class: "property-row", span { "Start point" } strong { "#{start.0}" } }
                                        div { class: "property-row", span { "End point" } strong { "#{end.0}" } }
                                    }
                                    if let ObjectKind::Circle { center, through } = &object.kind {
                                        div { class: "property-row", span { "Centre" } strong { "#{center.0}" } }
                                        div { class: "property-row", span { "Through" } strong { "#{through.0}" } }
                                    }
                                }
                                button {
                                    class: "delete-property",
                                    onclick: move |_| delete_selected(state),
                                    "Delete object"
                                }
                            }
                        } else {
                            div { class: "inspector-empty",
                                div { class: "empty-icon", "⌖" }
                                strong { "Nothing selected" }
                                span { "Select an object on the canvas or in the construction list." }
                            }
                        }
                    }
                    div { class: "inspector-section help-section",
                        strong { "Quick help" }
                        p { "Choose Point, then click anywhere on the canvas." }
                        p { "Choose Line or Circle, then select two points." }
                        p { "Use Select to move points and update dependent geometry." }
                    }
                }
            }
        }
    }
}

#[component]
fn GeometryShape(
    object: GeometryObject,
    first_point: Option<Vec2>,
    second_point: Option<Vec2>,
    selected: bool,
) -> Element {
    match object.kind {
        ObjectKind::Point { position } => {
            let (x, y) = world_to_canvas(position);
            rsx! {
                g { class: "geometry-object",
                    if selected {
                        circle { cx: "{x}", cy: "{y}", r: "10", class: "point-selection-ring" }
                    }
                    circle { cx: "{x}", cy: "{y}", r: "5.5", class: if selected { "geometry-point selected" } else { "geometry-point" } }
                    text { x: "{x + 10.0}", y: "{y - 10.0}", class: "point-label", "P{object.id.0}" }
                }
            }
        }
        ObjectKind::Line { .. } => {
            let (Some(a), Some(b)) = (first_point, second_point) else {
                return rsx! {};
            };
            let (ax, ay) = world_to_canvas(a);
            let (bx, by) = world_to_canvas(b);
            let dx = bx - ax;
            let dy = by - ay;
            let length = dx.hypot(dy).max(1.0);
            let ux = dx / length;
            let uy = dy / length;
            let extent = 2400.0;
            rsx! {
                line {
                    x1: "{ax - ux * extent}",
                    y1: "{ay - uy * extent}",
                    x2: "{ax + ux * extent}",
                    y2: "{ay + uy * extent}",
                    class: if selected { "geometry-line selected" } else { "geometry-line" }
                }
            }
        }
        ObjectKind::Circle { .. } => {
            let (Some(c), Some(p)) = (first_point, second_point) else {
                return rsx! {};
            };
            let (cx, cy) = world_to_canvas(c);
            let radius = c.distance(p) * PIXELS_PER_UNIT;
            rsx! {
                circle {
                    cx: "{cx}",
                    cy: "{cy}",
                    r: "{radius}",
                    class: if selected { "geometry-circle selected" } else { "geometry-circle" }
                }
            }
        }
    }
}

fn element_to_canvas(x: f64, y: f64) -> Option<(f64, f64)> {
    let rect = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("pnm-canvas"))
        .map(|element| element.get_bounding_client_rect());

    let Some(rect) = rect else {
        return Some((x, y));
    };

    let scale = (rect.width() / CANVAS_WIDTH as f64)
        .min(rect.height() / CANVAS_HEIGHT as f64);
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }

    // SVG's xMidYMid meet mode centres the fixed viewBox in the viewport.
    let offset_x = (rect.width() - CANVAS_WIDTH as f64 * scale) / 2.0;
    let offset_y = (rect.height() - CANVAS_HEIGHT as f64 * scale) / 2.0;
    let local_x = x - offset_x;
    let local_y = y - offset_y;
    if !(0.0..=CANVAS_WIDTH as f64).contains(&(local_x / scale))
        || !(0.0..=CANVAS_HEIGHT as f64).contains(&(local_y / scale))
    {
        return None;
    }

    Some((local_x / scale, local_y / scale))
}

fn world_to_canvas(point: Vec2) -> (f64, f64) {
    (
        ORIGIN_X + point.x * PIXELS_PER_UNIT,
        ORIGIN_Y - point.y * PIXELS_PER_UNIT,
    )
}

fn canvas_to_world(x: f64, y: f64) -> Vec2 {
    Vec2::new(
        (x - ORIGIN_X) / PIXELS_PER_UNIT,
        (ORIGIN_Y - y) / PIXELS_PER_UNIT,
    )
}

fn hit_test_point(construction: &Construction, x: f64, y: f64) -> Option<ObjectId> {
    construction
        .objects()
        .iter()
        .rev()
        .find_map(|object| {
            if let ObjectKind::Point { position } = &object.kind {
                let (px, py) = world_to_canvas(*position);
                if (px - x).hypot(py - y) <= 14.0 {
                    return Some(object.id);
                }
            }
            None
        })
}

fn handle_pointer_down(state: Signal<AppState>, x: f64, y: f64) {
    let world = canvas_to_world(x, y);
    let mut app = state.write();
    match app.tool {
        Tool::Select => {
            if let Some(id) = hit_test_point(&app.construction, x, y) {
                app.selected = Some(id);
                if app.construction.point_position(id).is_some() {
                    app.checkpoint();
                    app.dragging = Some(id);
                    app.status = format!("Moving point #{id}");
                }
            } else {
                app.selected = None;
                app.dragging = None;
            }
        }
        Tool::Point => {
            app.checkpoint();
            match app.construction.add_point(world) {
                Ok(id) => {
                    app.selected = Some(id);
                    app.status = format!("Created point #{id}");
                }
                Err(error) => app.status = error.to_string(),
            }
        }
        Tool::Line => {
            if let Some(id) = hit_test_point(&app.construction, x, y) {
                if let Some(anchor) = app.line_anchor {
                    if anchor != id {
                        app.checkpoint();
                        match app.construction.add_line(anchor, id) {
                            Ok(line) => {
                                app.selected = Some(line);
                                app.status = format!("Created line #{line}");
                            }
                            Err(error) => app.status = error.to_string(),
                        }
                        app.line_anchor = None;
                    }
                } else {
                    app.line_anchor = Some(id);
                    app.selected = Some(id);
                    app.status = format!("Point #{id} selected · choose the second point");
                }
            } else {
                app.status = "A line needs two existing points".to_string();
            }
        }
        Tool::Circle => {
            if let Some(id) = hit_test_point(&app.construction, x, y) {
                if let Some(anchor) = app.circle_anchor {
                    if anchor != id {
                        app.checkpoint();
                        match app.construction.add_circle(anchor, id) {
                            Ok(circle) => {
                                app.selected = Some(circle);
                                app.status = format!("Created circle #{circle}");
                            }
                            Err(error) => app.status = error.to_string(),
                        }
                        app.circle_anchor = None;
                    }
                } else {
                    app.circle_anchor = Some(id);
                    app.selected = Some(id);
                    app.status = format!("Centre #{id} selected · choose a point on the circle");
                }
            } else {
                app.status = "A circle needs two existing points".to_string();
            }
        }
    }
}

fn handle_pointer_move(state: Signal<AppState>, x: f64, y: f64) {
    let world = canvas_to_world(x, y);
    let mut app = state.write();
    if let Some(id) = app.dragging {
        match app.construction.move_point(id, world) {
            Ok(()) => app.status = format!("Point #{id} · x {:.2}, y {:.2}", world.x, world.y),
            Err(error) => app.status = error.to_string(),
        }
    }
}

fn new_project(state: Signal<AppState>) {
    let mut app = state.write();
    app.construction = Construction::new();
    app.selected = None;
    app.line_anchor = None;
    app.circle_anchor = None;
    app.dragging = None;
    app.undo.clear();
    app.redo.clear();
    app.filename = "untitled.pnm.json".to_string();
    app.status = "New empty construction".to_string();
}

fn undo(state: Signal<AppState>) {
    let mut app = state.write();
    if let Some(previous) = app.undo.pop() {
        app.redo.push(app.construction.clone());
        app.construction = previous;
        app.selected = None;
        app.dragging = None;
        app.status = "Undo completed".to_string();
    }
}

fn redo(state: Signal<AppState>) {
    let mut app = state.write();
    if let Some(next) = app.redo.pop() {
        app.undo.push(app.construction.clone());
        app.construction = next;
        app.selected = None;
        app.dragging = None;
        app.status = "Redo completed".to_string();
    }
}

fn delete_selected(state: Signal<AppState>) {
    let mut app = state.write();
    if let Some(id) = app.selected {
        app.checkpoint();
        match app.construction.remove_object(id) {
            Ok(removed) => {
                app.selected = None;
                app.status = format!("Deleted {} object(s)", removed.len());
            }
            Err(error) => app.status = error.to_string(),
        }
    }
}

#[component]
fn ObjectRow(
    object: GeometryObject,
    selected: bool,
    on_select: EventHandler<ObjectId>,
) -> Element {
    let id = object.id;
    let name = object_name(&object);
    let symbol = object_symbol(&object);
    rsx! {
        button {
            class: if selected { "object-row selected" } else { "object-row" },
            onclick: move |_| on_select.call(id),
            span { class: "object-dot", "{symbol}" }
            span { class: "object-label", "{name}" }
            span { class: "object-id", "#{id.0}" }
        }
    }
}

fn object_name(object: &GeometryObject) -> String {
    match &object.kind {
        ObjectKind::Point { .. } => format!("Point P{}", object.id.0),
        ObjectKind::Line { .. } => format!("Line {}", object.id.0),
        ObjectKind::Circle { .. } => format!("Circle {}", object.id.0),
    }
}

fn object_symbol(object: &GeometryObject) -> &'static str {
    match &object.kind {
        ObjectKind::Point { .. } => "•",
        ObjectKind::Line { .. } => "／",
        ObjectKind::Circle { .. } => "◯",
    }
}

fn data_url(mime: &str, content: &str) -> String {
    let encoded = utf8_percent_encode(content, NON_ALPHANUMERIC).to_string();
    format!("data:{mime};charset=utf-8,{encoded}")
}

fn export_svg(construction: &Construction) -> String {
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{CANVAS_WIDTH}\" height=\"{CANVAS_HEIGHT}\" viewBox=\"0 0 {CANVAS_WIDTH} {CANVAS_HEIGHT}\">\n<rect width=\"100%\" height=\"100%\" fill=\"#fbfaf7\"/>\n<g stroke=\"#e8e5de\" stroke-width=\"1\">\n"
    );
    for x in (0..=CANVAS_WIDTH).step_by(GRID_STEP as usize) {
        svg.push_str(&format!("<line x1=\"{x}\" y1=\"0\" x2=\"{x}\" y2=\"{CANVAS_HEIGHT}\"/>\n"));
    }
    for y in (0..=CANVAS_HEIGHT).step_by(GRID_STEP as usize) {
        svg.push_str(&format!("<line x1=\"0\" y1=\"{y}\" x2=\"{CANVAS_WIDTH}\" y2=\"{y}\"/>\n"));
    }
    svg.push_str("</g>\n<g stroke=\"#a9a59d\" stroke-width=\"1.2\">\n");
    svg.push_str(&format!("<line x1=\"0\" y1=\"{ORIGIN_Y}\" x2=\"{CANVAS_WIDTH}\" y2=\"{ORIGIN_Y}\"/><line x1=\"{ORIGIN_X}\" y1=\"0\" x2=\"{ORIGIN_X}\" y2=\"{CANVAS_HEIGHT}\"/>\n</g>\n"));

    for object in construction.objects() {
        match &object.kind {
            ObjectKind::Point { position } => {
                let (x, y) = world_to_canvas(*position);
                svg.push_str(&format!(
                    "<circle cx=\"{x:.3}\" cy=\"{y:.3}\" r=\"5.5\" fill=\"#c56b45\" stroke=\"#ffffff\" stroke-width=\"2\"/><text x=\"{:.3}\" y=\"{:.3}\" font-family=\"sans-serif\" font-size=\"13\" fill=\"#45433f\">P{}</text>\n",
                    x + 10.0,
                    y - 10.0,
                    object.id.0
                ));
            }
            ObjectKind::Line { start, end } => {
                if let (Some(a), Some(b)) = (construction.point_position(*start), construction.point_position(*end)) {
                    let (ax, ay) = world_to_canvas(a);
                    let (bx, by) = world_to_canvas(b);
                    let dx = bx - ax;
                    let dy = by - ay;
                    let length = dx.hypot(dy).max(1.0);
                    let ux = dx / length;
                    let uy = dy / length;
                    let extent = 2400.0;
                    svg.push_str(&format!(
                        "<line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\" stroke=\"#436b82\" stroke-width=\"2\"/>\n",
                        ax - ux * extent,
                        ay - uy * extent,
                        ax + ux * extent,
                        ay + uy * extent
                    ));
                }
            }
            ObjectKind::Circle { center, through } => {
                if let (Some(c), Some(p)) = (construction.point_position(*center), construction.point_position(*through)) {
                    let (cx, cy) = world_to_canvas(c);
                    let radius = c.distance(p) * PIXELS_PER_UNIT;
                    svg.push_str(&format!(
                        "<circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{radius:.3}\" fill=\"none\" stroke=\"#c56b45\" stroke-width=\"2\"/>\n"
                    ));
                }
            }
        }
    }
    svg.push_str("</svg>");
    svg
}

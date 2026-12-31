//! Reads and writes the crease pattern of a sheet of paper as a `.fold` file, the JSON format FOLD by Erik Demaine, Jason Ku
//! and Robert Lang (version 1.2). What has no place on the other side is listed, not dropped.

use crate::{Diagnostic, ImportError, ImportReport, Imported, Severity};
use pnm_core::geometry::{Corners, PaperColours, PaperConfig, PaperKind};
use pnm_core::metadata::MAX_TITLE_CHARS;
use pnm_core::origami::MAX_PAPER_CORNERS;
use pnm_core::pattern::{FoldWay, FoldedPart, Pattern, PatternEdge, MAX_CORNER, MAX_FOLDED};
use pnm_core::{
    Construction, GeometryError, GeometryObject, History, ImportSource, ObjectId, ObjectKind,
    Style, Vec2, MAX_ABS_COORDINATE, MAX_OBJECTS, MAX_PROJECT_BYTES, PARAMETER_TOLERANCE,
    RELATIVE_TOLERANCE,
};
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Display;

/// How many of a long list of things are named in a message.
const NAMED: usize = 8;

/// What a frame can say that follows from its vertices and edges, or that changes nothing here.
const NOTHING_NEW: [&str; 12] = [
    "file_creator",
    "file_classes",
    "frame_attributes",
    "frame_unit",
    "vertices_vertices",
    "vertices_edges",
    "vertices_faces",
    "edges_faces",
    "edges_length",
    "faces_vertices",
    "faces_edges",
    "faces_faces",
];

/// One picture of a file. The file itself is the first, and has the others.
#[derive(Deserialize)]
#[serde(expecting = "a FOLD file")]
struct Frame {
    file_spec: Option<serde_json::Value>,
    file_title: Option<String>,
    file_frames: Option<Vec<Frame>>,
    frame_title: Option<String>,
    frame_classes: Option<Vec<String>>,
    frame_parent: Option<usize>,
    frame_inherit: Option<bool>,
    vertices_coords: Option<Vec<Vec<f64>>>,
    edges_vertices: Option<Vec<Vec<usize>>>,
    edges_assignment: Option<Vec<String>>,
    /// In the first version its name was that of several.
    #[serde(rename = "edges_foldAngle", alias = "edges_foldAngles")]
    fold_angles: Option<Vec<Option<f64>>>,
    #[serde(flatten)]
    rest: BTreeMap<String, IgnoredAny>,
}

impl Frame {
    fn is(&self, class: &str) -> bool {
        self.frame_classes.iter().flatten().any(|c| c == class)
    }
}

/// What a frame says, or the one it inherits from.
fn told<'a, T>(
    frames: &[&'a Frame],
    at: usize,
    of: fn(&'a Frame) -> Option<&'a T>,
) -> Option<&'a T> {
    let mut at = at;
    // As many steps as there are frames, so that a ring of them has an end.
    for _ in frames {
        let frame = *frames.get(at)?;
        if let Some(found) = of(frame) {
            return Some(found);
        }
        at = frame
            .frame_parent
            .filter(|_| frame.frame_inherit == Some(true))?;
    }
    None
}

fn refuse<T>(why: impl Into<String>) -> Result<T, ImportError> {
    Err(ImportError::Geometry(GeometryError::Refused(why.into())))
}

fn unreadable(error: serde_json::Error) -> ImportError {
    // What was found instead can be as long as the file.
    let why: String = error.to_string().chars().take(200).collect();
    let what = if error.is_data() {
        "this is no FOLD file that can be read"
    } else {
        "the file is not valid JSON"
    };
    ImportError::Geometry(GeometryError::Refused(format!("{what}: {why}")))
}

/// The first of a list of things, and how many more there are.
fn listed<T: Display>(things: &[T]) -> String {
    let named: Vec<String> = things.iter().take(NAMED).map(T::to_string).collect();
    match things.len().saturating_sub(NAMED) {
        0 => named.join(", "),
        more => format!("{} and {more} more", named.join(", ")),
    }
}

/// Edges or vertices by their numbers, which count from 0 as in the file.
fn numbered([one, many]: [&str; 2], numbers: &[usize]) -> String {
    let word = if numbers.len() == 1 { one } else { many };
    format!("{word} {}", listed(numbers))
}

fn cross(a: Vec2, b: Vec2) -> f64 {
    a.x * b.y - a.y * b.x
}

fn dot(a: Vec2, b: Vec2) -> f64 {
    a.x * b.x + a.y * b.y
}

/// The corners of the smallest convex sheet that holds all `points`, anticlockwise from the lower left. A point that sticks
/// out no farther than `near` makes no corner.
fn sheet_round(mut points: Vec<Vec2>, near: f64) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut ring: Vec<Vec2> = Vec::new();
    for back in [false, true] {
        let from = ring.len();
        let mut step = |p: Vec2| {
            while let [.., a, b] = ring[from..] {
                if cross(b - a, p - a) > 0.0 {
                    break;
                }
                ring.pop();
            }
            ring.push(p);
        };
        if back {
            points.iter().rev().for_each(|p| step(*p));
        } else {
            points.iter().for_each(|p| step(*p));
        }
        // The next half begins with it.
        ring.pop();
    }
    // The farthest from the middle is a corner in any case.
    let far = (0..ring.len()).max_by(|a, b| ring[*a].length().total_cmp(&ring[*b].length()));
    let Some(far) = far else { return ring };
    ring.rotate_left(far);
    // So is what is farthest from the line between two corners, if it is not near it. Of too many corners not all are found.
    let mut kept = vec![0];
    let mut i = 0;
    while i < kept.len() && kept.len() <= 2 * MAX_PAPER_CORNERS {
        let from = kept[i];
        let to = kept.get(i + 1).copied().unwrap_or(ring.len());
        let (a, b) = (ring[from], ring[to % ring.len()]);
        let away = |k: usize| {
            if from == to % ring.len() {
                ring[k].distance(a)
            } else {
                cross(ring[k] - a, b - a).abs() / a.distance(b)
            }
        };
        match (from + 1..to).max_by(|j, k| away(*j).total_cmp(&away(*k))) {
            Some(k) if away(k) > near => kept.insert(i + 1, k),
            _ => i += 1,
        }
    }
    let mut out: Vec<Vec2> = Vec::new();
    for p in kept.iter().chain(&[0]).map(|i| &ring[*i]) {
        while let [.., a, b] = out[..] {
            if cross(*p - a, b - a).abs() > near * a.distance(*p) {
                break;
            }
            out.pop();
        }
        out.push(*p);
    }
    out.pop();
    let low = (0..out.len()).min_by(|a, b| {
        let along = |i: usize| out[i].x + out[i].y;
        along(*a).total_cmp(&along(*b))
    });
    out.rotate_left(low.unwrap_or(0));
    out
}

/// Where a vertex is on the sheet, and the sides it lies on, one bit for each; `None` when it is beside the sheet. One that is
/// as near as `near` to a corner or a side is there.
fn placed(corners: &[Vec2], p: Vec2, near: f64) -> Option<(Vec2, u8)> {
    let n = corners.len();
    if let Some(i) = corners.iter().position(|c| c.distance(p) <= near) {
        return Some((corners[i], 1 << i | 1 << ((i + n - 1) % n)));
    }
    let (mut at, mut sides, mut least) = (p, 0, near);
    for i in 0..n {
        let (a, b) = (corners[i], corners[(i + 1) % n]);
        let inward = Vec2::new(a.y - b.y, b.x - a.x) * (1.0 / a.distance(b));
        let depth = dot(inward, p - a);
        if depth < -near {
            return None;
        }
        if depth.abs() <= least {
            (at, sides, least) = (p - inward * depth, 1 << i, depth.abs());
        }
    }
    Some((at, sides))
}

/// A line of the pattern between two of its places.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    ends: [usize; 2],
    way: Option<FoldWay>,
    /// Where it stops short of half a turn, in degrees.
    angle: Option<f64>,
}

/// The same lines, with those joined that go straight on and are folded alike.
fn joined(places: &[Vec2], lines: &[Line]) -> Vec<Line> {
    let mut fans: Vec<Vec<usize>> = vec![Vec::new(); places.len()];
    for (i, line) in lines.iter().enumerate() {
        line.ends.iter().for_each(|end| fans[*end].push(i));
    }
    let end = |line: usize, place: usize| usize::from(lines[line].ends[1] == place);
    let leaving = |line: usize, place: usize| {
        let way = places[lines[line].ends[1 - end(line, place)]] - places[place];
        way * (1.0 / way.length())
    };
    // The line that goes on from each end of another. Where very many meet they are left as they are.
    let mut next: Vec<[Option<usize>; 2]> = vec![[None; 2]; lines.len()];
    for (place, fan) in fans.iter().enumerate() {
        for (k, i) in fan.iter().enumerate().filter(|_| fan.len() <= MAX_CORNER) {
            for j in &fan[k + 1..] {
                let (a, b) = (leaving(*i, place), leaving(*j, place));
                let straight = cross(a, b).abs() <= RELATIVE_TOLERANCE && dot(a, b) < 0.0;
                let free = next[*i][end(*i, place)].is_none() && next[*j][end(*j, place)].is_none();
                let alike = |a: &Line, b: &Line| (a.way, a.angle) == (b.way, b.angle);
                if straight && free && alike(&lines[*i], &lines[*j]) {
                    next[*i][end(*i, place)] = Some(*j);
                    next[*j][end(*j, place)] = Some(*i);
                }
            }
        }
    }
    let mut done = vec![false; lines.len()];
    let mut out = Vec::new();
    // What goes straight on comes to an end, so every row of lines has a first one.
    for first in 0..lines.len() {
        let Some(from) = (0..2).find(|side| next[first][*side].is_none()) else {
            continue;
        };
        if done[first] {
            continue;
        }
        let (mut line, mut side) = (first, 1 - from);
        while let Some(on) = next[line][side] {
            side = 1 - end(on, lines[line].ends[side]);
            line = on;
        }
        done[line] = true;
        out.push(Line {
            ends: [lines[first].ends[from], lines[line].ends[side]],
            ..lines[first]
        });
    }
    out
}

/// Adds an object as it is. The points of a pattern are many, and stay without a name.
fn put(
    construction: &mut Construction,
    kind: ObjectKind,
    folded: Option<FoldedPart>,
) -> Result<ObjectId, GeometryError> {
    let id = ObjectId(construction.next_id);
    construction.next_id = (id.0.checked_add(1)).ok_or(GeometryError::IdExhausted)?;
    let style = kind.is_point().then(|| Style {
        name_hidden: true,
        ..Style::default()
    });
    construction.objects.push(GeometryObject {
        id,
        kind,
        label: None,
        hidden: false,
        layer: 0,
        style,
        folds: folded.into_iter().collect(),
    });
    Ok(id)
}

/// All of a line, folded.
fn whole(way: FoldWay) -> FoldedPart {
    FoldedPart {
        way,
        angle: None,
        from: None,
        to: None,
    }
}

/// Reads the crease pattern of a FOLD file onto a sheet of paper as large as the usual one.
pub fn import(text: &str, file_name: Option<&str>) -> Result<Imported, ImportError> {
    if text.len() > MAX_PROJECT_BYTES {
        return Err(ImportError::TooLarge(MAX_PROJECT_BYTES));
    }
    let file: Frame =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(unreadable)?;
    let frames: Vec<&Frame> = std::iter::once(&file)
        .chain(file.file_frames.iter().flatten())
        .collect();
    let drawn = file.vertices_coords.is_some() && file.edges_vertices.is_some();
    let first = drawn && (file.is("creasePattern") || !file.is("foldedForm"));
    let at = if first {
        Some(0)
    } else {
        (1..frames.len()).find(|i| frames[*i].is("creasePattern"))
    };
    let Some(at) = at else {
        return refuse(if file.is("foldedForm") {
            "there is no crease pattern in this file, only the folded form"
        } else {
            "there is no crease pattern in this file"
        });
    };
    let coordinates = told(&frames, at, |f| f.vertices_coords.as_ref());
    let edges = told(&frames, at, |f| f.edges_vertices.as_ref()).filter(|e| !e.is_empty());
    let (Some(coordinates), Some(edges)) = (coordinates, edges) else {
        return refuse("the crease pattern in this file has no vertices or no edges");
    };
    let letters = told(&frames, at, |f| f.edges_assignment.as_ref());
    let angles = told(&frames, at, |f| f.fold_angles.as_ref());

    let (vertices, total) = (coordinates.len(), edges.len());
    if vertices.max(total) > MAX_OBJECTS {
        return refuse(format!(
            "the file has {vertices} vertices and {total} edges: at most {MAX_OBJECTS} of each are read"
        ));
    }
    for (what, count) in [
        ("assignments", letters.map(Vec::len)),
        ("fold angles", angles.map(Vec::len)),
    ] {
        if let Some(count) = count.filter(|count| *count != total) {
            return refuse(format!("the file has {total} edges, but {count} {what}"));
        }
    }
    let mut spots = Vec::with_capacity(vertices);
    for (i, vertex) in coordinates.iter().enumerate() {
        let [x, y, ..] = vertex[..] else {
            return refuse(format!("vertex {i} does not have two coordinates"));
        };
        let spot = Vec2::new(x, y);
        if !spot.is_valid() {
            return refuse(format!(
                "vertex {i} is too far out: coordinates go up to {MAX_ABS_COORDINATE}"
            ));
        }
        spots.push(spot);
    }
    let mut ends: Vec<[usize; 2]> = Vec::with_capacity(total);
    for (i, edge) in edges.iter().enumerate() {
        let [a, b] = edge[..] else {
            return refuse(format!("edge {i} does not have two ends"));
        };
        if a.max(b) >= vertices {
            return refuse(format!(
                "edge {i} goes to vertex {}, and there is none with this number",
                a.max(b)
            ));
        }
        ends.push([a, b]);
    }
    let letter = |i: usize| letters.map(|l| l[i].as_str());
    let angle = |i: usize| angles.and_then(|a| a[i]).unwrap_or(0.0);

    // The sheet is that inside the border, or round everything where none is given.
    let border: Vec<usize> = (0..total).filter(|i| letter(*i) == Some("B")).collect();
    let outer: Vec<Vec2> = if border.is_empty() {
        ends.iter().flatten().map(|v| spots[*v]).collect()
    } else {
        border
            .iter()
            .flat_map(|i| ends[*i].map(|v| spots[v]))
            .collect()
    };
    let (low, high) = outer.iter().fold((outer[0], outer[0]), |(low, high), p| {
        let low = Vec2::new(low.x.min(p.x), low.y.min(p.y));
        (low, Vec2::new(high.x.max(p.x), high.y.max(p.y)))
    });
    let usual = PaperConfig::of(PaperKind::Square).size;
    let scale = usual / (high.x - low.x).max(high.y - low.y);
    let no_sheet = "the edges of this file lie in one line: there is no sheet of paper";
    if !scale.is_finite() {
        return refuse(no_sheet);
    }
    let laid = |p: Vec2| (p - (low + high) * 0.5) * scale;
    // What a program has written with few decimals is known only half as precisely as what is worked out here.
    let near = PARAMETER_TOLERANCE.sqrt() * usual;
    let heights = || (coordinates.iter()).map(|c| c.get(2..).unwrap_or(&[]));
    let flat = heights().all(|c| {
        let first = coordinates[0].get(2..).unwrap_or(&[]);
        let of = |c: &[f64], i: usize| c.get(i).copied().unwrap_or(0.0);
        (0..c.len().max(first.len())).all(|i| (of(c, i) - of(first, i)).abs() * scale <= near)
    });
    if !flat {
        return refuse(
            "the vertices are not all at the same height: a folded form is no crease pattern",
        );
    }
    let corners = sheet_round(outer.into_iter().map(laid).collect(), near);
    if corners.len() > MAX_PAPER_CORNERS {
        return refuse(format!(
            "the sheet has more than {MAX_PAPER_CORNERS} corners, or is round: such a sheet cannot be read"
        ));
    }
    let square = PaperConfig::of(PaperKind::Square);
    let there = |c: &Vec2| square.corners().iter().any(|p| p.distance(*c) <= near);
    let (corners, paper) = if corners.len() == 4 && corners.iter().all(there) {
        (square.corners(), square)
    } else {
        let paper = PaperConfig {
            corners: Corners::new(&corners).unwrap_or(Corners::NONE),
            ..PaperConfig::of(PaperKind::Drawn)
        };
        (corners, paper)
    };
    if !paper.is_valid() {
        return refuse(no_sheet);
    }

    // The corners of the sheet come first among the places.
    let slack = PARAMETER_TOLERANCE * usual;
    let key = |p: Vec2| ((p.x / slack).round() as i64, (p.y / slack).round() as i64);
    let mut places = corners.clone();
    let mut known: HashMap<(i64, i64), usize> = HashMap::new();
    known.extend(corners.iter().enumerate().map(|(i, p)| (key(*p), i)));
    let mut place_of: Vec<Option<(usize, u8)>> = vec![None; vertices];
    let mut lines: Vec<Line> = Vec::new();
    let mut seen: HashSet<[usize; 2]> = HashSet::new();
    let mut marked = 0.0;
    let mut moved = Vec::new();
    let [mut cuts, mut joins, mut flats, mut unknown, mut bent] = [const { Vec::new() }; 5];
    let [mut against, mut idle, mut twice, mut tiny] = [const { Vec::new() }; 4];
    for (i, edge) in ends.iter().enumerate() {
        let turn = angle(i);
        let way = match letter(i) {
            Some("M") => Some(FoldWay::Mountain),
            Some("V") => Some(FoldWay::Valley),
            Some("B" | "U") => None,
            Some("F") => {
                flats.push(i);
                None
            }
            Some("C") => {
                cuts.push(i);
                continue;
            }
            Some("J") => {
                joins.push(i);
                continue;
            }
            Some(_) => {
                unknown.push(i);
                None
            }
            None if turn > 0.0 => Some(FoldWay::Valley),
            None if turn < 0.0 => Some(FoldWay::Mountain),
            None => None,
        };
        let wanted = match way {
            Some(FoldWay::Valley) => 180.0,
            Some(FoldWay::Mountain) => -180.0,
            None => 0.0,
        };
        // How far it is folded, unless that is by half a turn.
        let short =
            Some(turn.abs()).filter(|a| *a > 0.0 && *a < 180.0 * (1.0 - PARAMETER_TOLERANCE));
        let line_angle = short.filter(|_| way.is_some());
        if turn.abs() > 180.0 * (1.0 + PARAMETER_TOLERANCE) {
            bent.push(i);
        } else if turn * wanted < 0.0 || turn != 0.0 && wanted == 0.0 {
            against.push(i);
        }
        let mut here = [(0, 0); 2];
        for (here, vertex) in here.iter_mut().zip(*edge) {
            if place_of[vertex].is_none() {
                let at = laid(spots[vertex]);
                let Some((p, sides)) = placed(&corners, at, near).filter(|(p, _)| p.is_valid())
                else {
                    return refuse(format!(
                        "vertex {vertex} is outside the border of the sheet"
                    ));
                };
                if p.distance(at) > slack {
                    moved.push(vertex);
                }
                let place = *known.entry(key(p)).or_insert_with(|| {
                    places.push(p);
                    places.len() - 1
                });
                place_of[vertex] = Some((place, sides));
            }
            *here = place_of[vertex].unwrap_or_default();
        }
        let [(a, on), (b, also_on)] = here;
        if a == b {
            let [from, to] = edge.map(|v| spots[v]);
            if from.distance(to) * scale <= slack {
                return refuse(format!("edge {i} has no length"));
            }
            tiny.push(i);
            continue;
        }
        let along = on & also_on != 0;
        if letter(i) == Some("B") {
            if !along {
                return refuse(
                    "the outline of this sheet goes in, or it has a hole or several parts: only a whole sheet without \
                     corners that go in can be read",
                );
            }
            marked += places[a].distance(places[b]);
        } else if along {
            if way.is_some() {
                idle.push(i);
            }
        } else if seen.insert([a.min(b), a.max(b)]) {
            lines.push(Line {
                ends: [a, b],
                way,
                angle: line_angle,
            });
        } else {
            twice.push(i);
        }
    }
    let lines = joined(&places, &lines);
    let folded = lines.iter().filter(|line| line.way.is_some()).count();
    if folded > MAX_FOLDED {
        return refuse(format!(
            "the pattern has {folded} folded creases: a sheet can have at most {MAX_FOLDED}"
        ));
    }

    let mut construction = Construction::new_origami();
    History::default().enter_paper(&mut construction, paper, false)?;
    let mut ids: Vec<Option<ObjectId>> = vec![None; places.len()];
    for object in construction.objects() {
        if let ObjectKind::PaperCorner { index } = object.kind {
            ids[usize::from(index)] = Some(object.id);
        }
    }
    for line in &lines {
        let mut here = [ObjectId(0); 2];
        for (here, place) in here.iter_mut().zip(line.ends) {
            *here = match ids[place] {
                Some(id) => id,
                None => {
                    let position = places[place];
                    put(&mut construction, ObjectKind::Point { position }, None)?
                }
            };
            ids[place] = Some(*here);
        }
        let [start, end] = here;
        put(
            &mut construction,
            ObjectKind::Segment { start, end },
            line.way.map(|way| FoldedPart {
                angle: line.angle,
                ..whole(way)
            }),
        )?;
    }

    let mut diagnostics = Vec::new();
    let mut note = |severity: Severity, message: String| {
        diagnostics.push(Diagnostic {
            severity,
            label: None,
            message,
        });
    };
    if frames.len() > 1 {
        note(
            Severity::Unsupported,
            format!(
                "one crease pattern is read; other frames of the file that are left out: {}",
                frames.len() - 1
            ),
        );
    }
    let of_edges = [
        (
            Severity::Unsupported,
            cuts.as_slice(),
            "cuts are not supported; they are left out, and the paper is whole there",
        ),
        (
            Severity::Info,
            &joins,
            "joins are no creases of the paper and are left out",
        ),
        (
            Severity::Info,
            &flats,
            "flat creases, read as lines that are not folded, like unassigned ones",
        ),
        (
            Severity::Warning,
            &unknown,
            "an assignment that is not known; read as lines that are not folded",
        ),
        (
            Severity::Unsupported,
            &bent,
            "a fold angle beyond 180 degrees goes through the paper; it is read as 180",
        ),
        (
            Severity::Warning,
            &against,
            "the fold angle says something else than the assignment, which is what is read",
        ),
        (
            Severity::Warning,
            &idle,
            "a crease along the border folds nothing; read as the border",
        ),
        (
            Severity::Warning,
            &twice,
            "between the same places as an edge before, and left out",
        ),
        (
            Severity::Warning,
            &tiny,
            "too short to be told from a point, and left out",
        ),
    ];
    for (severity, numbers, what) in of_edges {
        if !numbers.is_empty() {
            let edges = numbered(["edge", "edges"], numbers);
            note(severity, format!("{edges}: {what}"));
        }
    }
    let used: HashSet<usize> = ends.iter().flatten().copied().collect();
    let alone: Vec<usize> = (0..vertices).filter(|v| !used.contains(v)).collect();
    for (numbers, what) in [
        (
            &moved,
            "a little beside the border in the file, and on it now",
        ),
        (&alone, "at the end of no edge, and left out"),
    ] {
        if !numbers.is_empty() {
            let vertices = numbered(["vertex", "vertices"], numbers);
            note(Severity::Info, format!("{vertices}: {what}"));
        }
    }
    let round: f64 = (0..corners.len())
        .map(|i| corners[i].distance(corners[(i + 1) % corners.len()]))
        .sum();
    if border.is_empty() {
        note(
            Severity::Warning,
            "no edge is marked as the border: the sheet is the smallest one that holds every edge"
                .into(),
        );
    } else if marked < round - near {
        note(
            Severity::Warning,
            "the border has gaps in the file: they are closed by straight lines".into(),
        );
    }
    let of_file = (file.rest.keys()).filter(|name| at > 0 && name.starts_with("file_"));
    let rest: Vec<String> = (frames[at].rest.keys().chain(of_file))
        .filter(|name| !NOTHING_NEW.contains(&name.as_str()))
        .map(|name| name.chars().take(40).collect())
        .collect();
    if !rest.is_empty() {
        note(Severity::Info, format!("not read: {}", listed(&rest)));
    }

    let version = (file.file_spec.as_ref())
        .and_then(serde_json::Value::as_f64)
        .map(|v| v.to_string());
    let title = frames[at].frame_title.as_ref().or(file.file_title.as_ref());
    construction.metadata.title = title
        .filter(|t| !t.is_empty())
        .map(|t| t.chars().take(MAX_TITLE_CHARS).collect());
    construction.metadata.generator = format!("PnM {} (FOLD import)", env!("CARGO_PKG_VERSION"));
    construction.metadata.source = Some(ImportSource {
        format: "fold".into(),
        format_version: version.clone(),
        file_name: file_name.map(|n| n.chars().take(256).collect()),
        skipped: Vec::new(),
    });
    construction.validate()?;
    let skipped = cuts.len() + joins.len() + twice.len() + tiny.len();
    Ok(Imported {
        construction,
        report: ImportReport {
            format: "FOLD".into(),
            format_version: version,
            total,
            imported: total - skipped,
            skipped,
            diagnostics,
        },
    })
}

/// The file and what could not be written.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldExport {
    pub text: String,
    pub skipped: Vec<String>,
}

#[derive(Serialize)]
struct Written<'a> {
    file_spec: f64,
    file_creator: &'a str,
    file_classes: [&'a str; 1],
    #[serde(skip_serializing_if = "Option::is_none")]
    file_title: Option<&'a str>,
    frame_classes: [&'a str; 1],
    frame_attributes: [&'a str; 1],
    frame_unit: &'a str,
    vertices_coords: Vec<[f64; 2]>,
    edges_vertices: Vec<[usize; 2]>,
    edges_assignment: Vec<&'a str>,
    #[serde(rename = "edges_foldAngle")]
    fold_angles: Vec<f64>,
    faces_vertices: Vec<Vec<usize>>,
}

/// Whether `p` is on the stroke from `a` to `b`.
fn is_on(p: Vec2, [a, b]: [Vec2; 2], slack: f64) -> bool {
    let (side, v) = (b - a, p - a);
    let long = side.length();
    cross(side, v).abs() <= slack * long
        && (-slack * long..=(long + slack) * long).contains(&dot(side, v))
}

/// The sheet with nothing on it.
fn bare(outline: Vec<Vec2>) -> Pattern {
    let n = outline.len();
    let side = |i: usize| PatternEdge {
        ends: [i, (i + 1) % n],
        way: None,
        angle: None,
        faces: [Some(0), None],
    };
    Pattern {
        corners: outline,
        edges: (0..n).map(side).collect(),
        faces: vec![(0..n).collect()],
        loose: Vec::new(),
    }
}

/// Writes the crease pattern of a sheet of paper as a FOLD file. Lines that are drawn and not folded are unassigned creases.
pub fn export(construction: &Construction) -> Result<FoldExport, GeometryError> {
    let refuse = |why: String| Err(GeometryError::Refused(why));
    let drawn = construction.shown();
    let Some(sheet) = drawn.paper_sheet().filter(|_| drawn.is_origami()) else {
        return refuse(
            "only a sheet of paper has a crease pattern: this is another geometry".into(),
        );
    };
    // The same figure with every line on it folded, so that all of them cut the sheet into faces.
    let mut all = drawn.clone().into_owned();
    let crease = |all: &mut Construction, ends: [Vec2; 2]| {
        let [start, end] = ends.map(|position| put(all, ObjectKind::Point { position }, None));
        let (start, end) = (start?, end?);
        put(
            all,
            ObjectKind::Segment { start, end },
            Some(whole(FoldWay::Valley)),
        )
    };
    for object in &mut all.objects {
        if object.kind.is_straight() && !object.kind.is_paper() && !object.hidden {
            // Of the parts of a line the last one that is given counts.
            object.folds.insert(0, whole(FoldWay::Valley));
        }
    }
    let equation = |o: &&GeometryObject| !o.hidden && matches!(o.kind, ObjectKind::Implicit { .. });
    let mut equations: Vec<ObjectId> = (drawn.objects().iter())
        .filter(equation)
        .map(|o| o.id)
        .collect();
    let straight = drawn.straight_geometries();
    // Those that are curves are no creases.
    equations.retain(|id| straight.contains_key(id));
    for id in &equations {
        let line = straight[id];
        let at = |t: f64| line.origin + line.direction * t;
        crease(&mut all, [at(line.min), at(line.max)])?;
    }
    let too_many = || {
        refuse(format!(
            "there are too many lines on this sheet: at most {MAX_FOLDED} can be written"
        ))
    };
    if (all.objects.iter()).filter(|o| !o.folds.is_empty()).count() > MAX_FOLDED {
        return too_many();
    }
    // A cell would repeat the lines that are not folded as well, so its copies are drawn instead.
    (all.objects).retain(|o| !matches!(o.kind, ObjectKind::Repeat { .. }));
    let mut folded: Vec<([Vec2; 2], (FoldWay, f64))> = Vec::new();
    for (id, parts) in drawn.crease_parts() {
        let copies = (drawn.get(id)).is_some_and(|o| matches!(o.kind, ObjectKind::Repeat { .. }));
        let mut before = None;
        for part in parts {
            if copies {
                crease(&mut all, part.ends)?;
            }
            let turn = part.way.map(|way| (way, part.angle.unwrap_or(180.0)));
            if let Some(turn) = turn {
                match folded.last_mut() {
                    Some((ends, _)) if before == Some(turn) && !copies => ends[1] = part.ends[1],
                    _ => folded.push((part.ends, turn)),
                }
            }
            before = turn;
        }
    }
    let pattern = match all.pattern() {
        Some(pattern) => pattern,
        None if all.is_cut() || !all.crease_parts().is_empty() => return too_many(),
        None => bare(sheet.outline.clone()),
    };

    // Places that are one lie up to twice as far apart as rounding goes.
    let slack = 2.0 * PARAMETER_TOLERANCE * sheet.reach();
    let mut written = Written {
        file_spec: 1.2,
        file_creator: "PnM",
        file_classes: ["singleModel"],
        file_title: construction.metadata.title.as_deref(),
        frame_classes: ["creasePattern"],
        frame_attributes: ["2D"],
        frame_unit: "unit",
        vertices_coords: Vec::new(),
        edges_vertices: Vec::new(),
        edges_assignment: Vec::new(),
        fold_angles: Vec::new(),
        faces_vertices: Vec::new(),
    };
    let mut numbers: Vec<Option<usize>> = vec![None; pattern.corners.len()];
    let vertices = &mut written.vertices_coords;
    let mut number = |i: usize| {
        *numbers[i].get_or_insert_with(|| {
            // Zero has no sign in the file.
            vertices.push([pattern.corners[i].x + 0.0, pattern.corners[i].y + 0.0]);
            vertices.len() - 1
        })
    };
    let mut strokes: Vec<[Vec2; 2]> = Vec::new();
    for edge in &pattern.edges {
        let ends = edge.ends.map(|i| pattern.corners[i]);
        let lies = |line: &[Vec2; 2]| ends.iter().all(|p| is_on(*p, *line, slack));
        let (letter, angle) = if edge.faces.contains(&None) {
            ("B", 0.0)
        } else {
            match folded.iter().rev().find(|(line, _)| lies(line)) {
                Some((_, (FoldWay::Mountain, angle))) => ("M", -angle),
                Some((_, (FoldWay::Valley, angle))) => ("V", *angle),
                None => ("U", 0.0),
            }
        };
        written.edges_vertices.push(edge.ends.map(&mut number));
        written.edges_assignment.push(letter);
        written.fold_angles.push(angle);
        strokes.push(ends);
    }
    let ring = |face: &Vec<usize>| face.iter().map(|i| number(*i)).collect();
    written.faces_vertices = pattern.faces.iter().map(ring).collect();

    let mut skipped: Vec<String> = Vec::new();
    if sheet.round.is_some() {
        skipped.push(format!(
            "the round sheet: written as a polygon with {} sides",
            written
                .edges_assignment
                .iter()
                .filter(|l| **l == "B")
                .count()
        ));
    }
    if (drawn.geometry.paper).is_some_and(|paper| paper.colours != PaperColours::default()) {
        skipped.push("the colours of the paper: the format has none".into());
    }
    if !pattern.loose.is_empty() {
        let at = |p: &Vec2| format!("({:.3}, {:.3})", p.x, p.y);
        let places: Vec<String> = pattern.loose.iter().map(at).collect();
        skipped.push(format!(
            "what ends on the paper with nothing to go on to: the stretch of a line up to {}",
            listed(&places)
        ));
    }
    let positions = drawn.positions();
    let (mut hidden, mut between) = (0, 0);
    for object in drawn.objects() {
        let name = || {
            let kind = serde_json::to_value(&object.kind).unwrap_or_default();
            let kind = kind["type"].as_str().unwrap_or_default().replace('_', " ");
            let label = object.label.as_deref();
            let name = label.map_or_else(|| format!("object {}", object.id.0), str::to_string);
            format!("{name} ({kind})")
        };
        match &object.kind {
            kind if kind.is_paper() => {}
            _ if object.hidden => hidden += usize::from(object.folds.is_empty()),
            ObjectKind::Repeat { .. } | ObjectKind::Cut { .. } => {}
            kind if kind.is_straight() || equations.contains(&object.id) => {}
            kind if kind.is_point() => {
                let place = positions.get(&object.id).copied();
                let on = |line: &&[Vec2; 2]| place.is_some_and(|p| is_on(p, **line, slack));
                let at_end = |line: &[Vec2; 2]| {
                    line.iter()
                        .any(|p| place.is_some_and(|q| p.distance(q) <= 2.0 * slack))
                };
                match strokes.iter().find(on) {
                    Some(line) => between += usize::from(!at_end(line)),
                    None => skipped.push(format!("{}: it is on no crease", name())),
                }
            }
            _ => skipped.push(format!("{}: a crease pattern has only creases", name())),
        }
    }
    let rest = [
        (
            between,
            "points on a crease that are no corner of the pattern",
        ),
        (hidden, "hidden objects"),
        (drawn.constraints.len(), "constraints"),
        (drawn.timeline.len(), "steps of the presentation"),
        (drawn.parameters.len(), "sliders"),
    ];
    for (count, what) in rest {
        if count > 0 {
            skipped.push(format!("{what}: {count}"));
        }
    }
    let text = serde_json::to_string(&written)
        .map_err(|error| GeometryError::Serialization(error.to_string()))?;
    Ok(FoldExport { text, skipped })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pnm_core::measure::Quantity;
    use pnm_core::origami::FoldCondition;
    use FoldWay::{Mountain, Valley};

    /// Two folds of Miura's across a square, and two zigzags up.
    const MIURA: &str = r#"{
        "file_spec": 1.1,
        "file_creator": "a hand",
        "file_title": "A small map",
        "frame_classes": ["creasePattern"],
        "vertices_coords": [[0,0],[1,0],[2,0],[3,0],[0,1],[1.5,1],[2.5,1],[3,1],
            [0,2],[1,2],[2,2],[3,2],[0,3],[1.5,3],[2.5,3],[3,3]],
        "edges_vertices": [[0,1],[1,2],[2,3],[3,7],[7,11],[11,15],[15,14],[14,13],[13,12],[12,8],[8,4],[4,0],
            [4,5],[5,6],[6,7],[8,9],[9,10],[10,11],[1,5],[5,9],[9,13],[2,6],[6,10],[10,14]],
        "edges_assignment": ["B","B","B","B","B","B","B","B","B","B","B","B",
            "M","V","M","V","M","V","V","V","V","M","M","M"]
    }"#;

    fn at(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// A file with a square of side 1 whose corners are the first four vertices, and more on it.
    fn square(vertices: &str, edges: &str, letters: &str) -> String {
        format!(
            r#"{{"vertices_coords": [[0,0],[1,0],[1,1],[0,1]{vertices}],
            "edges_vertices": [[0,1],[1,2],[2,3],[3,0]{edges}],
            "edges_assignment": ["B","B","B","B"{letters}]}}"#
        )
    }

    fn read(text: &str) -> Imported {
        let done = import(text, Some("a.fold")).unwrap();
        done.construction.validate().unwrap();
        done
    }

    fn refusal(text: &str) -> String {
        import(text, None).unwrap_err().to_string()
    }

    /// What is folded: every edge of the pattern in millionths, in order, and how many faces there are.
    type Shape = (Vec<([(i64, i64); 2], Option<bool>)>, usize);

    fn shape(pattern: &Pattern) -> Shape {
        let round = |i: usize| {
            let p = pattern.corners[i] * 1e6;
            (p.x.round() as i64, p.y.round() as i64)
        };
        let edge = |e: &PatternEdge| {
            let mut ends = e.ends.map(round);
            ends.sort_unstable();
            (ends, e.way.map(|way| way == Mountain))
        };
        let mut edges: Vec<_> = pattern.edges.iter().map(edge).collect();
        edges.sort_unstable();
        (edges, pattern.faces.len())
    }

    fn segments(c: &Construction) -> usize {
        let is = |o: &&GeometryObject| matches!(o.kind, ObjectKind::Segment { .. });
        c.objects().iter().filter(is).count()
    }

    #[test]
    fn a_small_map_is_read_and_folds_flat() {
        let done = read(MIURA);
        let c = &done.construction;
        assert_eq!(c.metadata.title.as_deref(), Some("A small map"));
        assert_eq!(done.report.format_version.as_deref(), Some("1.1"));
        assert_eq!((done.report.total, done.report.imported), (24, 24));
        assert!(done.report.diagnostics.is_empty(), "{:?}", done.report);
        let corners = [at(-4.0, -4.0), at(4.0, -4.0), at(4.0, 4.0), at(-4.0, 4.0)];
        assert_eq!(c.paper_sheet().unwrap().outline, corners);
        // Four corners and four sides, twelve more points and as many creases.
        assert_eq!((c.object_count(), segments(c)), (8 + 24, 12));
        let pattern = c.pattern().unwrap();
        assert_eq!(pattern.faces.len(), 9);
        assert!(pattern.loose.is_empty() && pattern.stiff().is_empty());
    }

    #[test]
    fn what_is_written_is_read_as_the_same_pattern() {
        let first = read(MIURA).construction;
        let out = export(&first).unwrap();
        assert!(out.skipped.is_empty(), "{:?}", out.skipped);
        let again = read(&out.text);
        assert!(again.report.diagnostics.is_empty(), "{:?}", again.report);
        let [a, b] = [&first, &again.construction].map(|c| shape(&c.pattern().unwrap()));
        assert_eq!(a, b);
        let file: serde_json::Value = serde_json::from_str(&out.text).unwrap();
        assert_eq!(file["file_spec"], 1.2);
        assert_eq!(file["file_classes"][0], "singleModel");
        assert_eq!(file["frame_classes"][0], "creasePattern");
        let list = |name: &str| file[name].as_array().unwrap().clone();
        let coordinates = list("vertices_coords");
        assert_eq!((coordinates.len(), list("edges_vertices").len()), (16, 24));
        for (letter, angle) in list("edges_assignment").iter().zip(list("edges_foldAngle")) {
            let wanted = match letter.as_str().unwrap() {
                "V" => 180.0,
                "M" => -180.0,
                _ => 0.0,
            };
            assert_eq!(angle, wanted);
        }
        // Every face goes round anticlockwise, and together they are the sheet.
        let place = |i: &serde_json::Value| {
            let p = &coordinates[i.as_u64().unwrap() as usize];
            at(p[0].as_f64().unwrap(), p[1].as_f64().unwrap())
        };
        let mut sum = 0.0;
        for face in list("faces_vertices") {
            let ring: Vec<Vec2> = face.as_array().unwrap().iter().map(place).collect();
            let next = ring.iter().cycle().skip(1);
            let area: f64 = ring
                .iter()
                .zip(next)
                .map(|(a, b)| cross(*a, *b) / 2.0)
                .sum();
            assert!(area > 0.0);
            sum += area;
        }
        assert!((sum - 64.0).abs() < 1e-9, "{sum}");
    }

    #[test]
    fn creases_that_go_straight_on_are_one_and_share_their_ends() {
        // A cross whose arms are folded alike, a diagonal to its middle, and a line on from there that is not folded.
        let done = read(&square(
            ",[0.5,0],[0.5,1],[0,0.5],[1,0.5],[0.5,0.5]",
            ",[4,8],[8,5],[6,8],[7,8],[0,8],[8,2]",
            r#","V","V","M","M","M","U""#,
        ));
        let c = &done.construction;
        assert_eq!(segments(c), 4);
        // The ends of the cross and its middle; the diagonal begins at the corner that is there.
        assert_eq!(c.object_count(), 8 + 5 + 4);
        let pattern = c.pattern().unwrap();
        assert_eq!(pattern.faces.len(), 5);
        let out = export(c).unwrap();
        assert_eq!(out.text.matches("\"U\"").count(), 1);
        let again = read(&out.text).construction;
        assert_eq!(shape(&again.pattern().unwrap()), shape(&pattern));
    }

    #[test]
    fn the_border_and_the_assignment_may_be_missing() {
        // Without a border the sheet is what holds everything.
        let open = MIURA.replace("\"B\"", "\"U\"");
        let done = read(&open);
        let shown = |done: &Imported| shape(&done.construction.pattern().unwrap());
        assert_eq!(shown(&done), shown(&read(MIURA)));
        assert_eq!(done.report.count(Severity::Warning), 1);
        // Without an assignment nothing is folded, unless the fold angles say so.
        let cut = MIURA.find(",\n        \"edges_assignment\"").unwrap();
        let bare = format!("{}}}", &MIURA[..cut]);
        let done = read(&bare);
        assert_eq!(segments(&done.construction), 6 + 2);
        assert!(done.construction.pattern().is_none());
        let angles =
            "0,0,0,0,0,0,0,0,0,0,0,0,-180,180,-180,180,-180,180,180,180,180,-180,-180,null";
        let told = format!("{}, \"edges_foldAngle\": [{angles}]}}", &MIURA[..cut]);
        let folded = |c: &Construction| c.objects().iter().filter(|o| !o.folds.is_empty()).count();
        assert_eq!(folded(&read(&told).construction), 11);
    }

    #[test]
    fn a_turned_sheet_with_few_decimals_is_whole() {
        // The unit square turned by 0.3, with what is on it, to five places.
        let (sin, cos) = 0.3_f64.sin_cos();
        let turned =
            |x: f64, y: f64| format!("[{:.5},{:.5}]", x * cos - y * sin, x * sin + y * cos);
        let third = 1.0 / 3.0;
        let places = [
            (0.0, 0.0),
            (third, 0.0),
            (1.0, 0.0),
            (1.0, third),
            (1.0, 1.0),
            (third, 1.0),
            (0.0, 1.0),
            (0.0, third),
            (third, third),
        ];
        let places: Vec<String> = places.iter().map(|(x, y)| turned(*x, *y)).collect();
        let text = format!(
            r#"{{"vertices_coords": [{}], "edges_vertices": [[0,1],[1,2],[2,3],[3,4],[4,5],[5,6],[6,7],[7,0],
            [1,8],[8,5],[7,8],[8,3]], "edges_assignment": ["B","B","B","B","B","B","B","B","V","V","M","V"]}}"#,
            places.join(",")
        );
        let done = read(&text);
        let pattern = done.construction.pattern().unwrap();
        assert_eq!(done.construction.paper_sheet().unwrap().outline.len(), 4);
        assert_eq!(pattern.faces.len(), 4);
        assert!(pattern.loose.is_empty(), "{:?}", pattern.loose);
    }

    #[test]
    fn what_is_not_supported_is_reported() {
        let mut text = square(
            ",[0.5,0],[0.5,1],[0,0.5],[0.5,0.5],[9,9]",
            ",[4,7],[7,5],[6,7],[0,7],[7,2],[4,7],[0,4],[1,7]",
            r#","V","C","J","F","X","M","M","M""#,
        );
        let angles = r#", "edges_foldAngle": [0,0,0,0,270,0,0,0,0,0,0,180], "faceOrders": [], "file_author": "x",
            "file_frames": [{"frame_classes": ["foldedForm"]}]}"#;
        text.truncate(text.len() - 1);
        text.push_str(angles);
        let done = read(&text);
        let report = &done.report;
        assert_eq!((report.total, report.imported, report.skipped), (12, 9, 3));
        let told = |what: &str, severity: Severity| {
            let found = report.diagnostics.iter().find(|d| d.message.contains(what));
            assert_eq!(
                found.map(|d| d.severity),
                Some(severity),
                "{what}: {report:?}"
            );
        };
        told("left out: 1", Severity::Unsupported);
        told("edge 5: cuts", Severity::Unsupported);
        told("edge 6: joins", Severity::Info);
        told("edge 8: an assignment", Severity::Warning);
        told("edge 4: a fold angle", Severity::Unsupported);
        told("edge 11: the fold angle", Severity::Warning);
        told("edge 10: a crease along", Severity::Warning);
        told("edge 9: between", Severity::Warning);
        told("edge 7: flat", Severity::Info);
        told("vertex 8: at the end of no", Severity::Info);
        told("not read: faceOrders, file_author", Severity::Info);
        assert_eq!(report.diagnostics.len(), 11);
    }

    #[test]
    fn a_crease_that_stops_at_an_angle_keeps_it() {
        let mut text = square(",[0.5,0],[0.5,1]", ",[4,5]", r#","V""#);
        text.truncate(text.len() - 1);
        text.push_str(r#", "edges_foldAngle": [0,0,0,0,70.5]}"#);
        let done = read(&text);
        assert!(done.report.diagnostics.is_empty(), "{:?}", done.report);
        let turn = |c: &Construction| -> Vec<_> {
            let edges = c.pattern().unwrap().edges.into_iter();
            edges.filter_map(|e| Some((e.way?, e.angle))).collect()
        };
        assert_eq!(turn(&done.construction), [(Valley, Some(70.5))]);
        let again = export(&done.construction).unwrap();
        assert!(again.text.contains("70.5"), "{}", again.text);
        assert_eq!(
            turn(&read(&again.text).construction),
            [(Valley, Some(70.5))]
        );
    }

    #[test]
    fn the_crease_pattern_among_several_frames_is_found() {
        let inner = MIURA.replace("\"file_spec\": 1.1,", "");
        let text = format!(
            r#"{{"file_spec": 1.2, "frame_classes": ["foldedForm"], "vertices_coords": [[0,0,1]], "edges_vertices": [],
            "file_frames": [{{"frame_classes": ["foldedForm"]}}, {inner}]}}"#
        );
        let done = read(&text);
        assert_eq!(done.construction.pattern().unwrap().faces.len(), 9);
        assert!(done.report.diagnostics[0].message.ends_with("left out: 2"));
        // A frame can take the edges from the one it belongs to, and none from itself.
        let folded = MIURA.replace("creasePattern", "foldedForm");
        let frame = |parent: u8| {
            format!(
                r#", "file_frames": [{{"frame_classes": ["creasePattern"], "frame_inherit": true, "frame_parent": {parent}}}]}}"#
            )
        };
        let with = |parent: u8| format!("{}{}", &folded[..folded.len() - 1], frame(parent));
        assert_eq!(read(&with(0)).report.total, 24);
        assert!(refusal(&with(1)).contains("no vertices"));
        assert!(refusal(&with(7)).contains("no vertices"));
        assert!(refusal(&folded).contains("only the folded form"));
    }

    #[test]
    fn what_cannot_be_read_is_refused_in_words() {
        let swap = |from: &str, to: &str| {
            let changed = MIURA.replacen(from, to, 1);
            assert_ne!(changed, MIURA, "{from}");
            refusal(&changed)
        };
        for (told, wanted) in [
            (refusal(""), "not valid JSON"),
            (refusal("{\"vertices_coords\": [[0,"), "not valid JSON"),
            (refusal("[]"), "no FOLD file"),
            (refusal("{}"), "no crease pattern"),
            (
                refusal("{\"schema_version\": 2, \"objects\": []}"),
                "no crease pattern",
            ),
            (swap("[1.5,1]", "[1.5]"), "vertex 5 does not have two"),
            (swap("[1.5,1]", "[1.5,\"1\"]"), "no FOLD file"),
            (swap("[1.5,1]", "[1.5,1e10]"), "vertex 5 is too far"),
            (swap("[1.5,1]", "[1.5,1e999]"), "number out of range"),
            (swap("[1.5,1]", "[1.5,NaN]"), "not valid JSON"),
            (
                swap("[1.5,1]", "[1.5,1,0.5]"),
                "folded form is no crease pattern",
            ),
            (swap("[1.5,1]", "[1.5,-1]"), "vertex 5 is outside"),
            (swap("[1.5,1]", "[0,1]"), "edge 12 has no length"),
            (swap("[4,5]", "[4,4]"), "edge 12 has no length"),
            (swap("[4,5]", "[4,16]"), "edge 12 goes to vertex 16"),
            (swap("[4,5]", "[4,-5]"), "no FOLD file"),
            (swap("[4,5]", "[4,5,6]"), "edge 12 does not have two ends"),
            (swap("\"M\",", ""), "24 edges, but 23 assignments"),
            // The corner at the lower right is pushed in.
            (swap("[3,0]", "[2.2,0.8]"), "goes in"),
            // A border inside.
            (swap("\"M\",\"V\",\"M\"", "\"B\",\"V\",\"M\""), "a hole"),
        ] {
            assert!(told.contains(wanted), "{told} for {wanted}");
        }
        // The same height everywhere is none.
        let raised = square(",[0.5,0,0],[0.5,1]", ",[4,5]", ",\"V\"");
        assert_eq!(read(&raised).construction.pattern().unwrap().faces.len(), 2);
        assert!(refusal(&raised.replace("[0,0],", "[0,0,2],")).contains("same height"));
        let line = r#"{"vertices_coords": [[0,0],[1,1],[2,2]], "edges_vertices": [[0,1],[1,2]]}"#;
        assert!(refusal(line).contains("one line"));
        assert!(refusal(&line.replace("[1,1],[2,2]", "[0,0],[0,0]")).contains("one line"));
        let large = " ".repeat(MAX_PROJECT_BYTES + 1);
        assert_eq!(
            import(&large, None),
            Err(ImportError::TooLarge(MAX_PROJECT_BYTES))
        );
    }

    #[test]
    fn a_round_sheet_and_too_many_creases_are_refused() {
        let round = |n: usize| {
            let place = |i: usize| {
                let (y, x) = (std::f64::consts::TAU * i as f64 / n as f64).sin_cos();
                format!("[{x},{y}]")
            };
            let places: Vec<String> = (0..n).map(place).collect();
            let edges: Vec<String> = (0..n).map(|i| format!("[{i},{}]", (i + 1) % n)).collect();
            format!(
                r#"{{"vertices_coords": [{}], "edges_vertices": [{}], "edges_assignment": [{}]}}"#,
                places.join(","),
                edges.join(","),
                vec!["\"B\""; n].join(",")
            )
        };
        assert_eq!(
            read(&round(8))
                .construction
                .paper_sheet()
                .unwrap()
                .outline
                .len(),
            8
        );
        for n in [9, 128, 5000, 99_990] {
            assert!(refusal(&round(n)).contains("more than 8 corners"), "{n}");
        }
        // One crease beside the other across the square.
        let across = |n: usize| {
            let [mut vertices, mut edges, mut letters] = [const { String::new() }; 3];
            for i in 0..n {
                let x = (i + 1) as f64 / (n + 1) as f64;
                vertices += &format!(",[{x},0],[{x},1]");
                edges += &format!(",[{},{}]", 4 + 2 * i, 5 + 2 * i);
                letters += ",\"M\"";
            }
            square(&vertices, &edges, &letters)
        };
        assert_eq!(segments(&read(&across(300)).construction), 300);
        let told = refusal(&across(MAX_FOLDED + 1));
        assert!(told.contains("4001 folded creases"), "{told}");
        // Many vertices that belong to nothing.
        let many = square(&",[0,0]".repeat(MAX_OBJECTS), "", "");
        assert!(refusal(&many).contains("at most 100000"));
    }

    #[test]
    fn a_figure_is_written_with_what_it_leaves_out() {
        let mut c = Construction::new_origami();
        let corner = |c: &Construction, name: &str| {
            let named = |o: &&GeometryObject| o.label.as_deref() == Some(name);
            c.objects().iter().find(named).unwrap().id
        };
        let bare: serde_json::Value = serde_json::from_str(&export(&c).unwrap().text).unwrap();
        assert_eq!(
            bare["edges_assignment"],
            serde_json::json!(["B", "B", "B", "B"])
        );
        assert_eq!(bare["faces_vertices"], serde_json::json!([[0, 1, 2, 3]]));
        // A crease from side to side that is a valley up to the diagonal, which is not folded.
        let (a, b, d) = (corner(&c, "A"), corner(&c, "B"), corner(&c, "D"));
        let onto = |point, target| vec![FoldCondition::Onto { point, target }];
        let upright = c.add_fold(onto(a, b), 0).unwrap();
        let slanted = c.add_fold(onto(b, d), 0).unwrap();
        c.fold_part(upright, at(0.0, -2.0), Some(Valley)).unwrap();
        let letters = |c: &Construction| {
            let text = export(c).unwrap().text;
            ["B", "M", "V", "U"].map(|l| text.matches(&format!("\"{l}\"")).count())
        };
        assert_eq!(letters(&c), [6, 0, 1, 3]);
        c.fold_line(slanted, Some(Mountain)).unwrap();
        assert_eq!(letters(&c), [6, 2, 1, 1]);
        assert!(export(&c).unwrap().skipped.is_empty());
        let loose = c.add_point(at(1.0, 3.0)).unwrap();
        let other = c.add_point(at(2.0, 3.5)).unwrap();
        c.add_point_on(upright, at(0.0, 2.0)).unwrap();
        c.add_segment(loose, other).unwrap();
        c.add_circle(loose, other).unwrap();
        c.add_text("words", at(0.0, 0.0), None).unwrap();
        c.add_measure(Quantity::Distance, vec![loose, other])
            .unwrap();
        assert_eq!(letters(&c), [6, 2, 1, 1]);
        let skipped = export(&c).unwrap().skipped;
        for what in [
            "(1.000, 3.000), (2.000, 3.500)",
            "E (point): it is on no crease",
            "F (point): it is on no crease",
            "(circle)",
            "(text)",
            "(measure)",
            "points on a crease that are no corner of the pattern: 1",
        ] {
            assert!(
                skipped.iter().any(|s| s.contains(what)),
                "{what}: {skipped:?}"
            );
        }
        assert_eq!(skipped.len(), 7);
        let plane = export(&Construction::new()).unwrap_err();
        assert!(matches!(plane, GeometryError::Refused(_)));
    }

    #[test]
    fn a_line_with_an_equation_is_written_too() {
        let mut c = Construction::new_origami();
        put(
            &mut c,
            ObjectKind::Implicit {
                expression: "x = 2".into(),
                refs: Vec::new(),
            },
            None,
        )
        .unwrap();
        c.validate().unwrap();
        let out = export(&c).unwrap();
        assert_eq!(out.text.matches("\"U\"").count(), 1);
        assert!(out.skipped.is_empty(), "{:?}", out.skipped);
    }

    #[test]
    fn copies_of_a_cell_are_written_and_a_cut_is_the_border() {
        let mut c = Construction::new_origami();
        let [p, q] = [at(-4.0, 0.0), at(4.0, 0.0)].map(|p| c.add_point(p).unwrap());
        let level = c.add_segment(p, q).unwrap();
        c.fold_line(level, Some(Valley)).unwrap();
        // A line in the cell that is not folded is not repeated either.
        let [r, s] = [at(-4.0, 0.5), at(4.0, 0.5)].map(|p| c.add_point(p).unwrap());
        c.add_segment(r, s).unwrap();
        let cell = [at(0.0, -1.0), at(1.0, -1.0), at(0.0, 1.0)].map(|p| c.add_point(p).unwrap());
        c.add_repeat(cell).unwrap();
        let count = |text: &str, letter: &str| text.matches(&format!("\"{letter}\"")).count();
        let out = export(&c).unwrap();
        assert_eq!(count(&out.text, "U"), 1);
        // At three heights, each of them one crease again, and the line that is not folded.
        let again = read(&out.text).construction;
        assert_eq!(segments(&again), 4);
        assert_eq!(
            [&c, &again].map(|c| c.pattern().unwrap().faces.len()),
            [4, 4]
        );

        let mut c = Construction::new_origami();
        let [p, q] = [at(-4.0, 2.0), at(4.0, 2.0)].map(|p| c.add_point(p).unwrap());
        c.add_cut(p, q, Vec::new()).unwrap();
        let out = export(&c).unwrap();
        assert_eq!(count(&out.text, "B"), 4);
        let sheet = read(&out.text).construction.paper_sheet().unwrap();
        assert_eq!(sheet.outline[2], at(4.0, 3.0));
    }

    #[test]
    fn a_broken_file_never_stops_the_reader() {
        let mut seed = 77_u64;
        let mut dice = |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as usize % below
        };
        let whole = export(&read(MIURA).construction).unwrap().text;
        let with = [
            "0",
            "1",
            "7",
            "9",
            "-",
            ".",
            "e",
            ",",
            "[",
            "]",
            "{",
            "}",
            "\"",
            ":",
            "null",
            "1e300",
            "-1e-300",
            "4294967295",
            "99999999999999999999",
            "0.3333333",
            "\"B\"",
            "\"M\"",
            "\"V\"",
            "\"F\"",
            "\"C\"",
            "[]",
            "[0,1]",
            "true",
        ];
        let mut good = 0;
        for round in 0..800 {
            let mut text = if round % 2 == 0 {
                whole.clone()
            } else {
                MIURA.to_string()
            };
            for _ in 0..=dice(3) {
                let from = dice(text.len());
                let long = [0, 1, 1, 1, 3, 40][dice(6)].min(text.len() - from);
                text.replace_range(from..from + long, with[dice(with.len())]);
            }
            if let Ok(done) = import(&text, None) {
                good += 1;
                done.construction.validate().unwrap();
                let out = export(&done.construction).unwrap();
                let _ = import(&out.text, None);
            }
        }
        // Not everything that is changed is broken by it.
        assert!((20..700).contains(&good), "{good}");
    }
}

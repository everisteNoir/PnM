//! The 3D view as it is seen, flat: the page draws that view and tells the engine what it has drawn, which writes it as
//! PDF and TikZ with the same writers as a figure of the plane.

use serde::Deserialize;

use crate::export::{
    write_pdf, write_tikz, ExportOptions, Scene, ScenePath, ScenePoint, SceneRegion, SceneText,
};
use crate::pdf_font::TrueType;
use crate::style::{is_color, Dash};
use crate::{ObjectId, Style, Vec2};

/// What was drawn. Places are in pixels from the upper left corner of the view, `y` downwards.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub width: f64,
    pub height: f64,
    pub faces: Vec<Face>,
    pub lines: Vec<Line>,
    pub dots: Vec<Dot>,
    pub words: Vec<Written>,
}

/// Flat pieces that are filled as one, all of them going round the same way.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Face {
    pub rings: Vec<Vec<[f64; 2]>>,
    pub color: String,
    pub strength: f64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub points: Vec<[f64; 2]>,
    pub color: String,
    pub strength: f64,
    pub dashed: bool,
    /// Its dashes when they are not the usual ones: with a dot between them for a mountain of folded paper.
    #[serde(default)]
    pub dashes: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dot {
    pub at: [f64; 2],
    pub color: String,
    pub label: String,
}

/// A line of words, centred on `at` or beginning there.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Written {
    /// The text it belongs to, and the lower left corner of that, for one with formulas.
    pub of: Option<(ObjectId, [f64; 2])>,
    pub text: String,
    pub at: [f64; 2],
    pub from_left: bool,
}

/// How far around what was drawn the picture reaches, in pixels.
const MARGIN: f64 = 28.0;
/// The width of a line, in pixels.
const LINE: f64 = 1.4;

impl Picture {
    /// The scene that the writers of a figure take: the part of the view in which something was drawn.
    fn scene(&self) -> Result<Scene, String> {
        let faces = self.faces.iter().flat_map(|f| f.rings.iter().flatten());
        let lines = self.lines.iter().flat_map(|l| &l.points);
        let words = self.words.iter().map(|w| &w.at);
        let places = faces
            .chain(lines)
            .chain(self.dots.iter().map(|d| &d.at))
            .chain(words);
        let (mut low, mut high) = ([self.width, self.height], [0.0f64, 0.0]);
        for place in places {
            if !place.iter().all(|v| v.is_finite()) {
                return Err("a place of the picture is not finite".into());
            }
            for (i, size) in [self.width, self.height].into_iter().enumerate() {
                low[i] = low[i].min((place[i] - MARGIN).max(0.0));
                high[i] = high[i].max((place[i] + MARGIN).min(size));
            }
        }
        if !(high[0] - low[0] > 1.0 && high[1] - low[1] > 1.0) {
            return Err("there is nothing to export".into());
        }
        let at = |[x, y]: [f64; 2]| Vec2::new(x, self.height - y);
        let style = |color: &str, strength: f64| Style {
            color: Some(color.to_string()).filter(|c| is_color(c)),
            opacity: (strength < 1.0).then_some(strength.max(0.0)),
            ..Style::default()
        };
        Ok(Scene {
            min: Vec2::new(low[0], self.height - high[1]),
            max: Vec2::new(high[0], self.height - low[1]),
            regions: self
                .faces
                .iter()
                .map(|face| SceneRegion {
                    rings: face
                        .rings
                        .iter()
                        .map(|ring| ring.iter().map(|p| at(*p)).collect())
                        .collect(),
                    whole: true,
                    strength: face.strength.clamp(0.0, 1.0),
                    style: style(&face.color, 1.0),
                })
                .collect(),
            textures: Vec::new(),
            points: self
                .dots
                .iter()
                .map(|dot| ScenePoint {
                    label: dot.label.clone(),
                    position: at(dot.at),
                    derived: false,
                    style: Style {
                        name_hidden: dot.label.is_empty(),
                        point_size: Some(3.5),
                        ..style(&dot.color, 1.0)
                    },
                })
                .collect(),
            lines: Vec::new(),
            circles: Vec::new(),
            polygons: Vec::new(),
            paths: self
                .lines
                .iter()
                .map(|line| ScenePath {
                    runs: vec![line.points.iter().map(|p| at(*p)).collect()],
                    filled: false,
                    style: Style {
                        width: Some(LINE),
                        dash: match line.dashes.len() {
                            4 if line.dashed => Dash::DashDot,
                            _ if line.dashed => Dash::Dashed,
                            _ => Dash::Solid,
                        },
                        ..style(&line.color, line.strength)
                    },
                })
                .collect(),
            texts: self
                .words
                .iter()
                .map(|words| SceneText {
                    of: words.of.map(|(id, corner)| (id, at(corner))),
                    tex: words.of.is_some().then(|| words.text.clone()),
                    name: false,
                    position: at(words.at),
                    rotation: 0.0,
                    text: words.text.clone(),
                    from_left: words.from_left,
                    serif: false,
                    scale: 1.0,
                })
                .collect(),
            shapes: Vec::new(),
        })
    }

    pub fn to_tikz(&self, options: &ExportOptions) -> Result<String, String> {
        Ok(write_tikz(&self.scene()?, options))
    }

    pub fn to_pdf(
        &self,
        options: &ExportOptions,
        font: Option<&TrueType>,
    ) -> Result<Vec<u8>, String> {
        Ok(write_pdf(self.scene()?, options, font))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_space_is_written_as_pdf_and_tikz() {
        let picture: Picture = serde_json::from_str(
            r##"{"width": 800, "height": 600,
            "faces": [{"rings": [[[100, 100], [200, 100], [200, 200]], [[200, 200], [100, 200], [100, 100]]], "color": "#1e8a66", "strength": 0.13}],
            "lines": [{"points": [[100, 100], [200, 100]], "color": "#111111", "strength": 1, "dashed": false},
                      {"points": [[100, 200], [150, 210], [200, 200]], "color": "#111111", "strength": 1, "dashed": true}],
            "dots": [{"at": [100, 100], "color": "#c8711a", "label": "A"}],
            "words": [{"of": null, "text": "V = 62.83", "at": [150, 150], "from_left": false},
                      {"of": [3, [16, 40]], "text": "$r^2$", "at": [16, 33], "from_left": true}]}"##,
        )
        .unwrap();
        let options = ExportOptions {
            grid: false,
            axes: false,
            ..ExportOptions::default()
        };
        let tikz = picture.to_tikz(&options).unwrap();
        for part in [
            "nonzero rule",
            "dash pattern",
            "draw=",
            "{A}",
            "V = 62.83",
            "$r^2$",
        ] {
            assert!(tikz.contains(part), "{part} in {tikz}");
        }
        // The picture ends a little beside what was drawn.
        assert!(
            tikz.contains("\\clip (0,362) rectangle (228,595);"),
            "{tikz}"
        );
        let pdf = String::from_utf8_lossy(&picture.to_pdf(&options, None).unwrap()).into_owned();
        assert!(pdf.contains("\nf\nQ") && pdf.contains("(A) Tj") && pdf.contains("(V = 62.83) Tj"));
        let empty =
            r#"{"width": 9, "height": 9, "faces": [], "lines": [], "dots": [], "words": []}"#;
        let empty: Picture = serde_json::from_str(empty).unwrap();
        assert!(empty.to_tikz(&options).is_err());
    }
}

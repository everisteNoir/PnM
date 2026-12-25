//! Per-object appearance. Every field is optional: an absent field means "the theme default".

use crate::GeometryError;
use serde::{Deserialize, Serialize};

pub const MIN_WIDTH: f64 = 0.5;
pub const MAX_WIDTH: f64 = 12.0;
pub const MIN_POINT_SIZE: f64 = 1.0;
pub const MAX_POINT_SIZE: f64 = 14.0;
/// Size of a measurement's number, in pixels; 12 when unset.
pub const MIN_TEXT_SIZE: f64 = 8.0;
pub const MAX_TEXT_SIZE: f64 = 40.0;
pub const DEFAULT_TEXT_SIZE: f64 = 12.0;
/// How far a name may be moved from its usual place, in pixels along each axis.
pub const MAX_NAME_OFFSET: f64 = 120.0;
/// How many ticks, arrows and arcs an object may be marked by.
pub const MAX_TICKS: u8 = 3;
pub const MAX_PARALLEL: u8 = 2;
pub const MAX_ARCS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

impl Dash {
    /// Dash pattern in multiples of the line width (on, off, on, off...). Empty for solid.
    pub fn pattern(self) -> &'static [f64] {
        match self {
            Self::Solid => &[],
            Self::Dashed => &[5.0, 3.5],
            Self::Dotted => &[0.1, 3.0],
            Self::DashDot => &[5.0, 3.0, 0.1, 3.0],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    /// `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Line width in pixels (screen) / points (exports).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    #[serde(default, skip_serializing_if = "is_solid")]
    pub dash: Dash,
    /// 0 (invisible) to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    /// Point radius in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_size: Option<f64>,
    /// A segment drawn as a vector, with an arrowhead at its end.
    #[serde(default, skip_serializing_if = "is_false")]
    pub arrow: bool,
    /// Size of a measurement's number in pixels (screen) / points (exports).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_size: Option<f64>,
    /// A point drawn without its name.
    #[serde(default, skip_serializing_if = "is_false")]
    pub name_hidden: bool,
    /// How far the name of a point stands from its usual place, right and down, in pixels. That of a curve is moved along
    /// the curve and away from it, so that it stays on its side when the curve turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_offset: Option<[f64; 2]>,
    /// A curve drawn with its name beside it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub name_shown: bool,
    /// Ticks across the middle of a segment, up to three: segments with as many are equal.
    #[serde(default, skip_serializing_if = "is_none")]
    pub ticks: u8,
    /// Arrows on the middle of a line, up to two: lines with as many are parallel.
    #[serde(default, skip_serializing_if = "is_none")]
    pub parallel: u8,
    /// The arcs of an angle, up to three: angles with as many are equal. Not set, or 1, it is one.
    #[serde(default, skip_serializing_if = "is_none")]
    pub arcs: u8,
    /// An angle of 90° marked by a square.
    #[serde(default, skip_serializing_if = "is_false")]
    pub square: bool,
    /// An angle drawn without its number.
    #[serde(default, skip_serializing_if = "is_false")]
    pub size_hidden: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_none(count: &u8) -> bool {
    *count == 0
}

fn is_solid(dash: &Dash) -> bool {
    *dash == Dash::Solid
}

/// Whether `text` is a colour as `#rrggbb`.
pub(crate) fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()))
}

impl Style {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn validate(&self) -> Result<(), GeometryError> {
        let bad = |message: &str| Err(GeometryError::InvalidProject(message.into()));
        if let Some(color) = &self.color {
            if !is_color(color) {
                return bad("style colour must look like #rrggbb");
            }
        }
        let in_range = |value: Option<f64>, lo: f64, hi: f64| {
            value.is_none_or(|v| v.is_finite() && (lo..=hi).contains(&v))
        };
        if !in_range(self.width, MIN_WIDTH, MAX_WIDTH) {
            return bad("style width is out of range");
        }
        if !in_range(self.opacity, 0.0, 1.0) {
            return bad("style opacity must be between 0 and 1");
        }
        if !in_range(self.point_size, MIN_POINT_SIZE, MAX_POINT_SIZE) {
            return bad("style point size is out of range");
        }
        if !in_range(self.text_size, MIN_TEXT_SIZE, MAX_TEXT_SIZE) {
            return bad("style text size is out of range");
        }
        if (self.name_offset.iter().flatten())
            .any(|v| !in_range(Some(*v), -MAX_NAME_OFFSET, MAX_NAME_OFFSET))
        {
            return bad("the name is too far from its object");
        }
        if self.ticks > MAX_TICKS || self.parallel > MAX_PARALLEL || self.arcs > MAX_ARCS {
            return bad("an object has at most three ticks or arcs, and two arrows");
        }
        Ok(())
    }

    /// How much larger than usual a measurement's number is written (1 when unset).
    pub fn text_scale(&self) -> f64 {
        self.text_size.unwrap_or(DEFAULT_TEXT_SIZE) / DEFAULT_TEXT_SIZE
    }

    /// Channels 0..=1 of the colour, if set.
    pub fn rgb(&self) -> Option<[f64; 3]> {
        let hex = self.color.as_deref()?;
        let channel =
            |i: usize| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(255)) / 255.0;
        Some([channel(1), channel(3), channel(5)])
    }
}

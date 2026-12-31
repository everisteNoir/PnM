//! Importers that turn foreign files into PnM constructions.
//!
//! Every importer returns the construction **and** an [`ImportReport`] that says, per object, what
//! was kept as an editable object and what was not. Nothing is dropped silently: anything PnM cannot
//! represent is listed in the report and its source XML is stored (bounded) in the document metadata.

pub mod fold;
pub mod geogebra;
pub mod ggb_export;

use pnm_core::{Construction, GeometryError};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Worth knowing, nothing lost that affects the geometry.
    Info,
    /// Imported, but something differs from the source (style, visibility, ambiguous choice).
    Warning,
    /// Not imported.
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Source label of the object, when the message concerns one.
    pub label: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ImportReport {
    pub format: String,
    pub format_version: Option<String>,
    /// Source objects found.
    pub total: usize,
    /// Source objects now present as editable PnM objects.
    pub imported: usize,
    /// Source objects that were not imported.
    pub skipped: usize,
    pub diagnostics: Vec<Diagnostic>,
}

impl ImportReport {
    pub fn count(&self, severity: Severity) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImportError {
    TooLarge(usize),
    NotXml(String),
    NotGeoGebra,
    Geometry(GeometryError),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge(limit) => write!(
                f,
                "the file exceeds the {} MiB import limit",
                limit / (1024 * 1024)
            ),
            Self::NotXml(message) => write!(f, "the file is not valid XML: {message}"),
            Self::NotGeoGebra => write!(f, "the XML is not a GeoGebra construction"),
            Self::Geometry(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<GeometryError> for ImportError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

/// Result of an import.
#[derive(Debug, Clone, PartialEq)]
pub struct Imported {
    pub construction: Construction,
    pub report: ImportReport,
}

/// What a file is, decided from its **content** (never from its extension alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// A PnM project (`schema_version` JSON).
    PnmProject,
    /// A `.ggb` archive: a ZIP whose entries include `geogebra.xml`.
    GeoGebraArchive,
    /// The bare `geogebra.xml` inside such an archive.
    GeoGebraXml,
    /// Recognised as nothing PnM can read. Angulus and the other catalogue formats are in this
    /// bucket until authorised samples and specifications exist; see `docs/COMPATIBILITY.md`.
    Unknown,
}

/// Recognises a file by its leading bytes. The ZIP check also looks for the `geogebra.xml` entry
/// name, so an arbitrary ZIP is not mistaken for GeoGebra.
pub fn detect(bytes: &[u8]) -> Format {
    if bytes.starts_with(b"PK\x03\x04") {
        let window = &bytes[..bytes.len().min(1 << 20)];
        return if window.windows(12).any(|w| w == b"geogebra.xml") {
            Format::GeoGebraArchive
        } else {
            Format::Unknown
        };
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let head = head.trim_start_matches('\u{feff}').trim_start();
    if head.starts_with('{') && head.contains("\"schema_version\"") {
        Format::PnmProject
    } else if head.starts_with('<') && head.contains("<geogebra") {
        Format::GeoGebraXml
    } else {
        Format::Unknown
    }
}

#[cfg(test)]
mod detect_tests {
    use super::*;

    #[test]
    fn recognises_by_content_not_extension() {
        assert_eq!(
            detect(b"{\"schema_version\":2,\"objects\":[]}"),
            Format::PnmProject
        );
        assert_eq!(
            detect(b"\xef\xbb\xbf<?xml version=\"1.0\"?><geogebra format=\"5\">"),
            Format::GeoGebraXml
        );
        assert_eq!(
            detect(b"PK\x03\x04....geogebra.xml...."),
            Format::GeoGebraArchive
        );
        assert_eq!(
            detect(b"PK\x03\x04....other.txt...."),
            Format::Unknown,
            "an arbitrary zip is not GeoGebra"
        );
        assert_eq!(detect(b"<svg/>"), Format::Unknown);
        assert_eq!(detect(b""), Format::Unknown);
    }
}

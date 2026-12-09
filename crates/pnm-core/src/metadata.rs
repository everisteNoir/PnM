//! Document metadata and the record of anything an import could not represent.

use crate::GeometryError;
use serde::{Deserialize, Serialize};

/// Longest document title.
pub const MAX_TITLE_CHARS: usize = 256;
/// Most skipped source elements kept with a document.
pub const MAX_SKIPPED_ITEMS: usize = 512;
/// Longest source snippet kept per skipped element, in bytes.
pub const MAX_SKIPPED_XML_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Application that wrote the document, for example `PnM 0.3.0`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub generator: String,
    /// Present when the document was created by importing another format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
}

/// Where an imported document came from, and what the import left behind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportSource {
    pub format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    /// Source elements PnM could not represent, kept verbatim (bounded) so nothing is silently lost.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<SkippedItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkippedItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub element_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    pub xml: String,
}

impl Metadata {
    pub fn validate(&self) -> Result<(), GeometryError> {
        let bad = |message: &str| Err(GeometryError::InvalidProject(message.into()));
        if self
            .title
            .as_ref()
            .is_some_and(|t| t.chars().count() > MAX_TITLE_CHARS)
        {
            return bad("document title is too long");
        }
        if let Some(source) = &self.source {
            if source.skipped.len() > MAX_SKIPPED_ITEMS
                || source
                    .skipped
                    .iter()
                    .any(|item| item.xml.len() > MAX_SKIPPED_XML_BYTES)
            {
                return bad("import record exceeds its size limits");
            }
        }
        Ok(())
    }
}

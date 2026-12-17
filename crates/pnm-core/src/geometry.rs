//! Which geometry a document lives in, kept apart from its curvature and its
//! drawing model.
//!
//! * the **family** is the kind of geometry (Euclidean, hyperbolic, spherical,
//!   projective). Projective geometry is an incidence geometry, not a curvature value;
//! * the **model** is how points are represented and drawn;
//! * curvature is fixed by the family (`K = -1` hyperbolic, `K = 0` Euclidean,
//!   `K = +1` spherical, none for projective) and is not stored.
//!
//! A document without a `geometry` field is Euclidean, so existing projects are read
//! and written unchanged.

use crate::GeometryError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeometryFamily {
    #[default]
    Euclidean,
    Hyperbolic,
    Spherical,
    Projective,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeometryModel {
    #[default]
    Cartesian,
    PoincareDisk,
    /// The hyperbolic plane as the disk in which its lines are straight chords. The same document as the
    /// Poincaré disk, drawn differently (see `view`).
    KleinDisk,
    /// The hyperbolic plane above a line, which is its boundary. Another drawing of the same document.
    UpperHalfPlane,
    Sphere,
    /// One hemisphere of the sphere seen from its centre, so that great circles are straight. Another
    /// drawing of the same document.
    Gnomonic,
    ProjectiveHomogeneous,
    /// The projective plane as the unit disk with opposite boundary points the same point: the upper hemisphere
    /// seen by stereographic projection (see `pconstruct`). The same document as the affine chart, drawn
    /// differently.
    ProjectiveDisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryConfig {
    #[serde(default)]
    pub family: GeometryFamily,
    #[serde(default)]
    pub model: GeometryModel,
}

impl GeometryFamily {
    /// Gaussian curvature of the constant-curvature families; `None` for projective geometry.
    pub fn curvature(self) -> Option<f64> {
        match self {
            Self::Euclidean => Some(0.0),
            Self::Hyperbolic => Some(-1.0),
            Self::Spherical => Some(1.0),
            Self::Projective => None,
        }
    }

    /// Whether lengths and angles mean something in this family.
    pub fn has_metric(self) -> bool {
        self != Self::Projective
    }

    /// The model a family uses unless the document says otherwise.
    pub fn default_model(self) -> GeometryModel {
        match self {
            Self::Euclidean => GeometryModel::Cartesian,
            Self::Hyperbolic => GeometryModel::PoincareDisk,
            Self::Spherical => GeometryModel::Sphere,
            Self::Projective => GeometryModel::ProjectiveHomogeneous,
        }
    }
}

impl GeometryConfig {
    pub fn new(family: GeometryFamily) -> Self {
        Self {
            family,
            model: family.default_model(),
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Rejects a family combined with a model that cannot represent it.
    pub fn validate(&self) -> Result<(), GeometryError> {
        let other_view = matches!(
            (self.family, self.model),
            (GeometryFamily::Projective, GeometryModel::ProjectiveDisk)
                | (GeometryFamily::Hyperbolic, GeometryModel::KleinDisk)
                | (GeometryFamily::Hyperbolic, GeometryModel::UpperHalfPlane)
                | (GeometryFamily::Spherical, GeometryModel::Gnomonic)
        );
        if self.model == self.family.default_model() || other_view {
            Ok(())
        } else {
            Err(GeometryError::InvalidProject(format!(
                "geometry model {:?} cannot represent {:?} geometry",
                self.model, self.family
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_euclidean_and_not_serialized() {
        let config = GeometryConfig::default();
        assert!(config.is_default());
        assert_eq!(config.family, GeometryFamily::Euclidean);
        assert_eq!(config.family.curvature(), Some(0.0));
    }

    #[test]
    fn curvature_follows_the_family_and_projective_has_none() {
        assert_eq!(GeometryFamily::Hyperbolic.curvature(), Some(-1.0));
        assert_eq!(GeometryFamily::Spherical.curvature(), Some(1.0));
        assert_eq!(GeometryFamily::Projective.curvature(), None);
        assert!(!GeometryFamily::Projective.has_metric());
    }

    #[test]
    fn mismatched_family_and_model_are_rejected() {
        for family in [
            GeometryFamily::Euclidean,
            GeometryFamily::Hyperbolic,
            GeometryFamily::Spherical,
            GeometryFamily::Projective,
        ] {
            assert!(GeometryConfig::new(family).validate().is_ok());
        }
        let bad = GeometryConfig {
            family: GeometryFamily::Projective,
            model: GeometryModel::PoincareDisk,
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn the_projective_disk_is_a_view_of_the_projective_family_only() {
        let disk = |family| GeometryConfig {
            family,
            model: GeometryModel::ProjectiveDisk,
        };
        assert!(disk(GeometryFamily::Projective).validate().is_ok());
        assert!(disk(GeometryFamily::Spherical).validate().is_err());
        assert!(disk(GeometryFamily::Euclidean).validate().is_err());
    }
}

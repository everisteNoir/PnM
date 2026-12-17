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
    /// The sphere with opposite points counted as one (see `elliptic`).
    Elliptic,
    /// A plane whose constant curvature is chosen (see `kappa`).
    Curvature,
    /// Spacetime with one space and one time dimension.
    Minkowski,
    /// A rectangle with its opposite edges glued (see `quotient`).
    Torus,
    /// A strip whose ends are glued after a half turn.
    Mobius,
    /// A rectangle glued like a torus one way and like a Möbius strip the other.
    KleinBottle,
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
    /// The plane of chosen curvature, drawn conformally.
    CurvaturePlane,
    MinkowskiPlane,
    FlatTorus,
    MobiusStrip,
    FlatKleinBottle,
    /// The elliptic plane as the closed unit disk whose opposite rim points are one point, seen conformally.
    EllipticDisk,
    /// The projective plane as the unit disk with opposite boundary points the same point: the upper hemisphere
    /// seen by stereographic projection (see `pconstruct`). The same document as the affine chart, drawn
    /// differently.
    ProjectiveDisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryConfig {
    #[serde(default)]
    pub family: GeometryFamily,
    #[serde(default)]
    pub model: GeometryModel,
    /// The chosen curvature of the `curvature` family, in `[-1, 1]`; no other family has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curvature: Option<f64>,
}

impl GeometryFamily {
    /// Gaussian curvature of the constant-curvature families; `None` for projective geometry.
    pub fn curvature(self) -> Option<f64> {
        match self {
            Self::Euclidean | Self::Minkowski | Self::Torus | Self::Mobius | Self::KleinBottle => {
                Some(0.0)
            }
            Self::Hyperbolic => Some(-1.0),
            Self::Spherical | Self::Elliptic => Some(1.0),
            Self::Projective | Self::Curvature => None,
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
            Self::Elliptic => GeometryModel::EllipticDisk,
            Self::Curvature => GeometryModel::CurvaturePlane,
            Self::Minkowski => GeometryModel::MinkowskiPlane,
            Self::Torus => GeometryModel::FlatTorus,
            Self::Mobius => GeometryModel::MobiusStrip,
            Self::KleinBottle => GeometryModel::FlatKleinBottle,
        }
    }
}

impl GeometryConfig {
    pub fn new(family: GeometryFamily) -> Self {
        Self {
            family,
            model: family.default_model(),
            curvature: (family == GeometryFamily::Curvature).then_some(0.0),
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
                | (
                    GeometryFamily::Spherical | GeometryFamily::Elliptic,
                    GeometryModel::Gnomonic
                )
        );
        let curvature = match self.curvature {
            Some(k) => self.family == GeometryFamily::Curvature && (-1.0..=1.0).contains(&k),
            None => self.family != GeometryFamily::Curvature,
        };
        if !curvature {
            return Err(GeometryError::InvalidProject(
                "only a plane of chosen curvature has one, between -1 and 1".into(),
            ));
        }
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
            curvature: None,
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn the_projective_disk_is_a_view_of_the_projective_family_only() {
        let disk = |family| GeometryConfig {
            family,
            model: GeometryModel::ProjectiveDisk,
            curvature: None,
        };
        assert!(disk(GeometryFamily::Projective).validate().is_ok());
        assert!(disk(GeometryFamily::Spherical).validate().is_err());
        assert!(disk(GeometryFamily::Euclidean).validate().is_err());
    }
}

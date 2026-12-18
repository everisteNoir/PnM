//! Which geometry a document lives in, kept apart from its curvature and its
//! drawing model.
//!
//! * the **family** is the kind of geometry (Euclidean, hyperbolic, spherical,
//!   projective). Projective geometry is an incidence geometry, not a curvature value;
//! * the **model** is how points are represented and drawn;
//! * curvature is `K = -1` hyperbolic, `K = 0` Euclidean, `K = +1` spherical and elliptic, none for
//!   projective, unless a bent document says otherwise (see `bend`): the hyperbolic, spherical and
//!   elliptic planes may hold a `curvature` of that sign and the `unit` it is counted in.
//!
//! A document without a `geometry` field is Euclidean, so existing projects are read
//! and written unchanged.

use crate::bend::MIN_CURVATURE;
use crate::{GeometryError, MAX_ABS_COORDINATE};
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
    /// One of the nine Cayley–Klein planes, chosen by its `signature` (see `ck`).
    CayleyKlein,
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
    /// A Cayley–Klein plane in its projective chart, where every line is straight.
    CayleyKleinChart,
}

/// The two numbers of a Cayley–Klein plane: `k1`, the curvature of its distances, and `k2`, the kind of its
/// angles (see `ck`). Both are in `[-1, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignatureConfig {
    pub k1: f64,
    pub k2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeometryConfig {
    #[serde(default)]
    pub family: GeometryFamily,
    #[serde(default)]
    pub model: GeometryModel,
    /// The chosen curvature in `[-1, 1]`: of the `curvature` family, or of a bent hyperbolic, spherical
    /// or elliptic plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curvature: Option<f64>,
    /// The length a curvature of 1 or -1 belongs to; a bent plane has one, along with its curvature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<f64>,
    /// The signature of a Cayley–Klein plane; only that family has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<SignatureConfig>,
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
            Self::Projective | Self::Curvature | Self::CayleyKlein => None,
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
            Self::CayleyKlein => GeometryModel::CayleyKleinChart,
        }
    }
}

impl GeometryConfig {
    pub fn new(family: GeometryFamily) -> Self {
        Self {
            family,
            model: family.default_model(),
            curvature: (family == GeometryFamily::Curvature).then_some(0.0),
            unit: None,
            signature: (family == GeometryFamily::CayleyKlein)
                .then_some(SignatureConfig { k1: 0.0, k2: 0.0 }),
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
        let unit = self
            .unit
            .is_none_or(|u| u.is_finite() && u > 0.0 && u <= MAX_ABS_COORDINATE);
        let curvature = match (self.family, self.curvature, self.unit) {
            (GeometryFamily::Curvature, Some(k), None) => (-1.0..=1.0).contains(&k),
            (GeometryFamily::Curvature, _, _) => false,
            (_, None, None) => true,
            (GeometryFamily::Hyperbolic, Some(k), Some(_)) => (-1.0..=-MIN_CURVATURE).contains(&k),
            (GeometryFamily::Spherical | GeometryFamily::Elliptic, Some(k), Some(_)) => {
                (MIN_CURVATURE..=1.0).contains(&k)
            }
            _ => false,
        };
        let signature = match (self.family, self.signature) {
            (GeometryFamily::CayleyKlein, Some(s)) => {
                crate::ck::Signature::new(s.k1, s.k2).is_some()
                    && self.curvature.is_none()
                    && self.unit.is_none()
            }
            (GeometryFamily::CayleyKlein, None) => false,
            (_, signature) => signature.is_none(),
        };
        if !curvature || !unit || !signature {
            return Err(GeometryError::InvalidProject(
                "this geometry cannot have this curvature".into(),
            ));
        }
        // A bent plane is also drawn as it is built flat.
        let bent = self.curvature.is_some() && self.model == GeometryModel::CurvaturePlane;
        if self.model == self.family.default_model() || other_view || bent {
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
            GeometryFamily::CayleyKlein,
        ] {
            assert!(GeometryConfig::new(family).validate().is_ok());
        }
        let bad = GeometryConfig {
            family: GeometryFamily::Projective,
            model: GeometryModel::PoincareDisk,
            ..GeometryConfig::default()
        };
        assert!(bad.validate().is_err());
    }

    #[test]
    fn the_projective_disk_is_a_view_of_the_projective_family_only() {
        let disk = |family| GeometryConfig {
            family,
            model: GeometryModel::ProjectiveDisk,
            ..GeometryConfig::default()
        };
        assert!(disk(GeometryFamily::Projective).validate().is_ok());
        assert!(disk(GeometryFamily::Spherical).validate().is_err());
        assert!(disk(GeometryFamily::Euclidean).validate().is_err());
    }

    #[test]
    fn only_a_cayley_klein_plane_has_a_signature_and_it_is_in_the_square() {
        let mut ck = GeometryConfig::new(GeometryFamily::CayleyKlein);
        assert!(ck.validate().is_ok());
        ck.signature = Some(SignatureConfig { k1: 1.0, k2: -1.0 });
        assert!(ck.validate().is_ok());
        ck.signature = Some(SignatureConfig { k1: 1.5, k2: 0.0 });
        assert!(ck.validate().is_err());
        ck.signature = None;
        assert!(ck.validate().is_err());
        let mut flat = GeometryConfig::new(GeometryFamily::Euclidean);
        flat.signature = Some(SignatureConfig { k1: 0.0, k2: 1.0 });
        assert!(flat.validate().is_err());
    }
}

//! Annotation model v1 (SA-021): associative aligned dimensions.
//!
//! A dimension stores two *references*, never a measured value. The
//! value is computed deterministically in the core from current
//! geometry on every read, so moving an element (SA-020
//! `UpdateElement`) updates every dimension that references it — the
//! Revit associative behaviour. References are element endpoints /
//! centres (resolved from the live element payload) or free plan
//! points. Deleting a referenced element is refused by the command
//! bus (no silent dangling annotation), mirroring hosted openings.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bim::{DisciplineShape, ElementKind, LevelId, Point2};
use crate::model::{ElementId, Project};
use crate::units::{Length, Quantity};

/// Stable UUID identity for a dimension annotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DimensionId(pub Uuid);

impl DimensionId {
    pub fn new(id: Uuid) -> Self {
        Self(id)
    }
    pub fn value(&self) -> Uuid {
        self.0
    }
    pub fn is_nil(&self) -> bool {
        self.0 == Uuid::nil()
    }
}

/// One end of an aligned dimension: a live reference into the model,
/// or a free plan point (metres).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "ref", rename_all = "snake_case")]
pub enum RefPoint {
    /// Free plan point; does not follow any element.
    Free { point: Point2 },
    /// Start point of a wall/beam.
    ElementStart { element_id: ElementId },
    /// End point of a wall/beam.
    ElementEnd { element_id: ElementId },
    /// Centre: wall/beam midpoint, column position, floor centroid,
    /// hosted opening centre along its host wall.
    ElementCenter { element_id: ElementId },
}

impl RefPoint {
    /// Referenced element, if any.
    pub fn element_id(&self) -> Option<ElementId> {
        match self {
            RefPoint::Free { .. } => None,
            RefPoint::ElementStart { element_id }
            | RefPoint::ElementEnd { element_id }
            | RefPoint::ElementCenter { element_id } => Some(*element_id),
        }
    }
}

/// An aligned dimension between two reference points. `offset` is the
/// signed perpendicular distance (metres) from the measured segment to
/// the dimension line, for placement only — it never affects the
/// value. `level` optionally scopes the annotation to a plan view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlignedDimension {
    pub id: DimensionId,
    pub a: RefPoint,
    pub b: RefPoint,
    pub offset: Quantity<Length>,
    #[serde(default)]
    pub level: Option<LevelId>,
}

impl Project {
    pub fn dimensions(&self) -> &[AlignedDimension] {
        &self.dimensions
    }

    pub fn dimension(&self, id: DimensionId) -> Option<&AlignedDimension> {
        self.dimensions.iter().find(|d| d.id == id)
    }

    /// True if any dimension references `element_id` (deletion guard).
    pub fn dimension_references(&self, element_id: ElementId) -> bool {
        self.dimensions
            .iter()
            .any(|d| d.a.element_id() == Some(element_id) || d.b.element_id() == Some(element_id))
    }

    /// Resolve a reference point against current geometry. `None` if
    /// the referenced element is missing or has no such point (e.g.
    /// start/end of a column, centre of a generic element).
    pub fn resolve_ref_point(&self, reference: &RefPoint) -> Option<Point2> {
        let point = |x: f64, y: f64| Point2::new(x, y).ok();
        match reference {
            RefPoint::Free { point: p } => Some(*p),
            RefPoint::ElementStart { element_id } => match self.element(*element_id)?.kind() {
                ElementKind::Wall { start, .. }
                | ElementKind::Beam { start, .. }
                | ElementKind::RoomSeparator { start, .. }
                | ElementKind::Stair { start, .. }
                | ElementKind::Ramp { start, .. } => Some(*start),
                ElementKind::Discipline { shape, .. } => match shape {
                    DisciplineShape::Segment { start, .. } => Some(*start),
                    DisciplineShape::Point { position, .. } => Some(*position),
                    _ => None,
                },
                _ => None,
            },
            RefPoint::ElementEnd { element_id } => match self.element(*element_id)?.kind() {
                ElementKind::Wall { end, .. }
                | ElementKind::Beam { end, .. }
                | ElementKind::RoomSeparator { end, .. }
                | ElementKind::Stair { end, .. }
                | ElementKind::Ramp { end, .. } => Some(*end),
                ElementKind::Discipline { shape, .. } => match shape {
                    DisciplineShape::Segment { end, .. } => Some(*end),
                    DisciplineShape::Point { position, .. } => Some(*position),
                    _ => None,
                },
                _ => None,
            },
            RefPoint::ElementCenter { element_id } => {
                let element = self.element(*element_id)?;
                match element.kind() {
                    ElementKind::Wall { start, end, .. }
                    | ElementKind::Beam { start, end, .. }
                    | ElementKind::Stair { start, end, .. }
                    | ElementKind::Ramp { start, end, .. } => point(
                        (start.x.value() + end.x.value()) / 2.0,
                        (start.y.value() + end.y.value()) / 2.0,
                    ),
                    ElementKind::Column { position, .. }
                    | ElementKind::Component { position, .. } => Some(*position),
                    ElementKind::Floor { boundary, .. }
                    | ElementKind::Roof { boundary, .. }
                    | ElementKind::Ceiling { boundary, .. } => {
                        if boundary.is_empty() {
                            return None;
                        }
                        let n = boundary.len() as f64;
                        point(
                            boundary.iter().map(|p| p.x.value()).sum::<f64>() / n,
                            boundary.iter().map(|p| p.y.value()).sum::<f64>() / n,
                        )
                    }
                    ElementKind::Door {
                        type_id,
                        host_wall,
                        offset_along_wall,
                    }
                    | ElementKind::Window {
                        type_id,
                        host_wall,
                        offset_along_wall,
                    } => {
                        let width = match self.type_by_id(*type_id).map(|t| &t.kind) {
                            Some(crate::bim::TypeKind::Door { width, .. })
                            | Some(crate::bim::TypeKind::Window { width, .. }) => width.value(),
                            _ => return None,
                        };
                        let (start, end) = match self.element(*host_wall)?.kind() {
                            ElementKind::Wall { start, end, .. } => (*start, *end),
                            _ => return None,
                        };
                        let length = start.distance_to(&end);
                        if length <= 0.0 {
                            return None;
                        }
                        let along = offset_along_wall.value() + width / 2.0;
                        point(
                            start.x.value() + (end.x.value() - start.x.value()) / length * along,
                            start.y.value() + (end.y.value() - start.y.value()) / length * along,
                        )
                    }
                    ElementKind::WallOpening {
                        host_wall,
                        offset_along_wall,
                        shape,
                        ..
                    } => {
                        // SA-079: bounding-box centre along the host wall.
                        let (start, end) = match self.element(*host_wall)?.kind() {
                            ElementKind::Wall { start, end, .. } => (*start, *end),
                            _ => return None,
                        };
                        let length = start.distance_to(&end);
                        if length <= 0.0 {
                            return None;
                        }
                        let along = offset_along_wall.value() + shape.width_m() / 2.0;
                        point(
                            start.x.value() + (end.x.value() - start.x.value()) / length * along,
                            start.y.value() + (end.y.value() - start.y.value()) / length * along,
                        )
                    }
                    ElementKind::Room { location, .. } => Some(*location),
                    ElementKind::RoomSeparator { start, end, .. } => point(
                        (start.x.value() + end.x.value()) / 2.0,
                        (start.y.value() + end.y.value()) / 2.0,
                    ),
                    ElementKind::Mesh { vertices, .. } => {
                        if vertices.is_empty() {
                            return None;
                        }
                        let n = vertices.len() as f64;
                        point(
                            vertices.iter().map(|v| v.x.value()).sum::<f64>() / n,
                            vertices.iter().map(|v| v.y.value()).sum::<f64>() / n,
                        )
                    }
                    ElementKind::Discipline { shape, .. } => match shape {
                        DisciplineShape::Segment { start, end, .. } => point(
                            (start.x.value() + end.x.value()) / 2.0,
                            (start.y.value() + end.y.value()) / 2.0,
                        ),
                        DisciplineShape::Point { position, .. } => Some(*position),
                        DisciplineShape::Polygon { boundary, .. } => {
                            let n = boundary.len() as f64;
                            point(
                                boundary.iter().map(|p| p.x.value()).sum::<f64>() / n,
                                boundary.iter().map(|p| p.y.value()).sum::<f64>() / n,
                            )
                        }
                        DisciplineShape::Terrain { points } => {
                            let n = points.len() as f64;
                            point(
                                points.iter().map(|p| p.position.x.value()).sum::<f64>() / n,
                                points.iter().map(|p| p.position.y.value()).sum::<f64>() / n,
                            )
                        }
                    },
                    ElementKind::Generic => None,
                }
            }
        }
    }

    /// Current measured value of a dimension in metres, computed from
    /// live geometry (associative). `None` if unresolvable.
    pub fn dimension_value(&self, id: DimensionId) -> Option<f64> {
        let dimension = self.dimension(id)?;
        let a = self.resolve_ref_point(&dimension.a)?;
        let b = self.resolve_ref_point(&dimension.b)?;
        Some(a.distance_to(&b))
    }

    /// Validate all dimension annotations (called from
    /// [`Project::validate`]); id uniqueness is claimed there.
    pub(crate) fn validate_dimensions(&self) -> Result<(), String> {
        for dimension in &self.dimensions {
            if !dimension.offset.is_finite() {
                return Err("dimension.offset_not_finite: offset must be finite".into());
            }
            if let Some(level) = dimension.level {
                if self.level(level).is_none() {
                    return Err(format!(
                        "dimension.level_not_found: level {:?} does not exist",
                        level.value()
                    ));
                }
            }
            let a = self.resolve_ref_point(&dimension.a).ok_or_else(|| {
                "dimension.ref_not_found: first reference does not resolve to a point".to_string()
            })?;
            let b = self.resolve_ref_point(&dimension.b).ok_or_else(|| {
                "dimension.ref_not_found: second reference does not resolve to a point".to_string()
            })?;
            if a.distance_to(&b) < 0.01 {
                return Err(format!(
                    "dimension.too_short: measured distance must be >= 0.01 m, got {}",
                    a.distance_to(&b)
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dimension_id_nil() {
        assert!(super::DimensionId::new(uuid::Uuid::nil()).is_nil());
    }
}

use sanad_core::command::{Command, CommandBus};
use sanad_core::model::{Element, ElementId, Project};
use sanad_core::units::{Length, Quantity};
use serde_json;
use uuid::Uuid;

#[test]
fn element_ids_are_stable_and_unique() {
    let id_a = Uuid::new_v4();
    let id_b = Uuid::new_v4();
    assert_ne!(id_a, id_b);
    let a = Element::new(ElementId::new(id_a), "a".into());
    let b = Element::new(ElementId::new(id_b), "b".into());
    assert_ne!(a.id(), b.id());
    // The identifier survives copying the element.
    let a_copy = a.clone();
    assert_eq!(a.id(), a_copy.id());
}

#[test]
fn element_id_is_uuid() {
    let id = Uuid::new_v4();
    let _: Uuid = Element::new(ElementId::new(id), "x".into()).id().value();
}

#[test]
fn element_id_survives_serialization_round_trip() {
    let id = Uuid::new_v4();
    let element = Element::new(ElementId::new(id), "e1".into());
    let json = serde_json::to_string(&element).unwrap();
    let restored: Element = serde_json::from_str(&json).unwrap();
    assert_eq!(element.id(), restored.id());
    assert_eq!(element.name(), restored.name());
}

#[test]
fn project_element_count_tracks_adds() {
    let id = Uuid::new_v4();
    let mut project = Project::empty();
    let cmd = sanad_core::command::Command::CreateProject {
        id,
        name: "P".into(),
    };
    sanad_core::command::CommandBus::apply(&cmd, &mut project);
    assert_eq!(project.element_count(), 0);
    let eid1 = ElementId::new(Uuid::new_v4());
    let eid2 = ElementId::new(Uuid::new_v4());
    CommandBus::apply(
        &Command::AddElement {
            id: eid1,
            project_id: id,
            name: "e1".into(),
        },
        &mut project,
    );
    CommandBus::apply(
        &Command::AddElement {
            id: eid2,
            project_id: id,
            name: "e2".into(),
        },
        &mut project,
    );
    assert_eq!(project.element_count(), 2);
}

#[test]
fn project_serialization_round_trip() {
    let id = Uuid::new_v4();
    let mut project = Project::empty();
    let cmd = sanad_core::command::Command::CreateProject {
        id,
        name: "P".into(),
    };
    sanad_core::command::CommandBus::apply(&cmd, &mut project);
    let eid = ElementId::new(Uuid::new_v4());
    CommandBus::apply(
        &Command::AddElement {
            id: eid,
            project_id: id,
            name: "e1".into(),
        },
        &mut project,
    );
    let json = serde_json::to_string(&project).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(project.id(), restored.id());
    assert_eq!(project.name(), restored.name());
    assert_eq!(project.element_count(), restored.element_count());
    assert_eq!(restored.elements()[0].id(), eid);
}

#[test]
fn quantity_try_new_accepts_finite() {
    let q = Quantity::<Length>::try_new(1.5).expect("finite value should be accepted");
    assert!((q.value() - 1.5).abs() < f64::EPSILON);
    assert!(q.is_finite());
}

#[test]
fn quantity_try_new_rejects_nan() {
    let result = Quantity::<Length>::try_new(f64::NAN);
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("finite"));
}

#[test]
fn quantity_try_new_rejects_positive_infinity() {
    let result = Quantity::<Length>::try_new(f64::INFINITY);
    assert!(result.is_err());
}

#[test]
fn quantity_try_new_rejects_negative_infinity() {
    let result = Quantity::<Length>::try_new(f64::NEG_INFINITY);
    assert!(result.is_err());
}

#[test]
fn quantity_deserialize_accepts_finite() {
    let json = r#"2.5"#;
    let q: Quantity<Length> = serde_json::from_str(json).expect("finite json should deserialize");
    assert!((q.value() - 2.5).abs() < f64::EPSILON);
}

#[test]
fn quantity_deserialize_rejects_nan() {
    let json = r#"NaN"#;
    let result: Result<Quantity<Length>, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn quantity_deserialize_rejects_positive_infinity() {
    let json = r#"Infinity"#;
    let result: Result<Quantity<Length>, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn quantity_deserialize_rejects_negative_infinity() {
    let json = r#"-Infinity"#;
    let result: Result<Quantity<Length>, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn deserialized_element_rejects_nil_id() {
    let json = r#"{"id":"00000000-0000-0000-0000-000000000000","name":"e1"}"#;
    let result: Result<Element, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn deserialized_element_rejects_empty_name() {
    let id = Uuid::new_v4();
    let json = format!(r#"{{"id":"{}","name":""}}"#, id);
    let result: Result<Element, _> = serde_json::from_str(&json);
    assert!(result.is_err());
}

#[test]
fn deserialized_element_rejects_whitespace_name() {
    let id = Uuid::new_v4();
    let json = format!(r#"{{"id":"{}","name":"   "}}"#, id);
    let result: Result<Element, _> = serde_json::from_str(&json);
    assert!(result.is_err());
}

#[test]
fn deserialized_element_round_trip_preserves_id() {
    let id = Uuid::new_v4();
    let element = Element::new(ElementId::new(id), "e1".into());
    let json = serde_json::to_string(&element).unwrap();
    let restored: Element = serde_json::from_str(&json).unwrap();
    assert_eq!(element.id(), restored.id());
    assert_eq!(element.name(), restored.name());
}

#[test]
fn deserialized_project_rejects_nil_initialized_id() {
    let json = r#"{"id":"00000000-0000-0000-0000-000000000000","name":"P","elements":[],"initialized":true}"#;
    let result: Result<Project, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn deserialized_project_rejects_uninitialized_with_data() {
    let id = Uuid::new_v4();
    let json = format!(
        r#"{{"id":"{}","name":"P","elements":[],"initialized":false}}"#,
        id
    );
    let result: Result<Project, _> = serde_json::from_str(&json);
    assert!(result.is_err());
}

#[test]
fn deserialized_project_rejects_empty_name() {
    let json = r#"{"id":"550e8400-e29b-41d4-a716-446655440000","name":"","elements":[],"initialized":true}"#;
    let result: Result<Project, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn deserialized_project_rejects_nil_element_id() {
    let json = r#"{"id":"550e8400-e29b-41d4-a716-446655440000","name":"P","elements":[{"id":"00000000-0000-0000-0000-000000000000","name":"e1"}],"initialized":true}"#;
    let result: Result<Project, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn deserialized_project_rejects_duplicate_element_ids() {
    let id = Uuid::new_v4();
    let json = format!(
        r#"{{"id":"550e8400-e29b-41d4-a716-446655440000","name":"P","elements":[{{"id":"{}","name":"e1"}},{{"id":"{}","name":"e2"}}],"initialized":true}}"#,
        id, id
    );
    let result: Result<Project, _> = serde_json::from_str(&json);
    assert!(result.is_err());
}

#[test]
fn deserialized_project_round_trip_preserves_state() {
    let pid = Uuid::new_v4();
    let mut project = Project::empty();
    CommandBus::apply(
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
        &mut project,
    );
    let eid = ElementId::new(Uuid::new_v4());
    CommandBus::apply(
        &Command::AddElement {
            id: eid,
            project_id: pid,
            name: "e1".into(),
        },
        &mut project,
    );
    let json = serde_json::to_string(&project).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(project, restored);
    assert_eq!(restored.elements()[0].id(), eid);
}

#[test]
fn project_empty_is_serializable() {
    let empty = Project::empty();
    let json = serde_json::to_string(&empty).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(empty, restored);
    assert!(!restored.is_initialized());
    assert_eq!(restored.id(), Uuid::nil());
    assert_eq!(restored.element_count(), 0);
}

#[test]
fn deserialized_uninitialized_project_rejects_populated_id() {
    let json = r#"{"id":"550e8400-e29b-41d4-a716-446655440000","name":"","elements":[],"initialized":false}"#;
    let result: Result<Project, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

#[test]
fn deserialized_uninitialized_project_rejects_elements() {
    let json = r#"{"id":"00000000-0000-0000-0000-000000000000","name":"","elements":[{"id":"550e8400-e29b-41d4-a716-446655440000","name":"e1"}],"initialized":false}"#;
    let result: Result<Project, _> = serde_json::from_str(json);
    assert!(result.is_err());
}

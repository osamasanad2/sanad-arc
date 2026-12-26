use sanad_core::model::{Element, Project};
use uuid::Uuid;

#[test]
fn element_ids_are_stable_and_unique() {
    let a = Element::new("a".into());
    let b = Element::new("b".into());
    assert_ne!(a.id, b.id);
    assert_eq!(a.id, a.id);
}

#[test]
fn element_id_is_uuid() {
    let _: Uuid = Element::new("x".into()).id.0;
}

#[test]
fn project_element_count_tracks_adds() {
    let mut project = Project::new("P".into());
    assert_eq!(project.element_count(), 0);
    project.add_element(Element::new("e1".into()));
    project.add_element(Element::new("e2".into()));
    assert_eq!(project.element_count(), 2);
}

#[test]
fn project_serialization_round_trip() {
    let mut project = Project::new("P".into());
    project.add_element(Element::new("e1".into()));
    let json = serde_json::to_string(&project).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(project, restored);
}

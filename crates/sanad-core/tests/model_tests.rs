use sanad_core::command::{Command, CommandBus};
use sanad_core::model::{Element, ElementId, Project};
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
    let cmd = sanad_core::command::Command::CreateProject { id, name: "P".into() };
    sanad_core::command::CommandBus::apply(&cmd, &mut project);
    assert_eq!(project.element_count(), 0);
    let eid1 = ElementId::new(Uuid::new_v4());
    let eid2 = ElementId::new(Uuid::new_v4());
    CommandBus::apply(
        &Command::AddElement { id: eid1, project_id: id, name: "e1".into() },
        &mut project,
    );
    CommandBus::apply(
        &Command::AddElement { id: eid2, project_id: id, name: "e2".into() },
        &mut project,
    );
    assert_eq!(project.element_count(), 2);
}

#[test]
fn project_serialization_round_trip() {
    let id = Uuid::new_v4();
    let mut project = Project::empty();
    let cmd = sanad_core::command::Command::CreateProject { id, name: "P".into() };
    sanad_core::command::CommandBus::apply(&cmd, &mut project);
    let eid = ElementId::new(Uuid::new_v4());
    CommandBus::apply(
        &Command::AddElement { id: eid, project_id: id, name: "e1".into() },
        &mut project,
    );
    let json = serde_json::to_string(&project).unwrap();
    let restored: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(project.id(), restored.id());
    assert_eq!(project.name(), restored.name());
    assert_eq!(project.element_count(), restored.element_count());
    assert_eq!(restored.elements()[0].id(), eid);
}

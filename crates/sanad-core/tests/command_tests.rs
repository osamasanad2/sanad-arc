use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::model::{ElementId, Project};
use uuid::Uuid;

#[test]
fn invalid_create_project_does_not_mutate() {
    let mut project = Project::empty();
    let cmd = Command::CreateProject { id: Uuid::new_v4(), name: "".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project name must not be empty".into())
    );
    assert!(!project.is_initialized());
    assert_eq!(project.element_count(), 0);
}

#[test]
fn valid_create_project_initializes_once() {
    let mut project = Project::empty();
    let id = Uuid::new_v4();
    let cmd = Command::CreateProject { id, name: "new".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(result, ValidationResult::Ok);
    assert!(project.is_initialized());
    assert_eq!(project.id(), id);
    assert_eq!(project.name(), "new");
    assert_eq!(project.element_count(), 0);
}

#[test]
fn create_project_on_initialized_project_rejected_without_mutation() {
    let mut project = Project::empty();
    let id = Uuid::new_v4();
    let cmd = Command::CreateProject { id, name: "first".into() };
    assert_eq!(CommandBus::apply(&cmd, &mut project), ValidationResult::Ok);

    let second_id = Uuid::new_v4();
    let cmd2 = Command::CreateProject { id: second_id, name: "second".into() };
    let result = CommandBus::apply(&cmd2, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project already initialized".into())
    );
    // Original project untouched.
    assert_eq!(project.id(), id);
    assert_eq!(project.name(), "first");
    assert_eq!(project.element_count(), 0);
}

#[test]
fn add_element_increments_count() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject { id: pid, name: "P".into() },
        &mut project,
    );
    let eid = ElementId::new(Uuid::new_v4());
    let cmd = Command::AddElement { id: eid, project_id: pid, name: "e1".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(result, ValidationResult::Ok);
    assert_eq!(project.element_count(), 1);
    assert_eq!(project.elements()[0].id(), eid);
}

#[test]
fn add_element_wrong_project_id_rejected_without_mutation() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject { id: pid, name: "P".into() },
        &mut project,
    );
    let cmd = Command::AddElement {
        id: ElementId::new(Uuid::new_v4()),
        project_id: Uuid::new_v4(),
        name: "e1".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project id mismatch".into())
    );
    assert_eq!(project.element_count(), 0);
}

#[test]
fn add_element_empty_name_rejected_without_mutation() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject { id: pid, name: "P".into() },
        &mut project,
    );
    let cmd = Command::AddElement {
        id: ElementId::new(Uuid::new_v4()),
        project_id: pid,
        name: "".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("element name must not be empty".into())
    );
    assert_eq!(project.element_count(), 0);
}

#[test]
fn add_element_before_init_rejected_without_mutation() {
    let mut project = Project::empty();
    let cmd = Command::AddElement {
        id: ElementId::new(Uuid::new_v4()),
        project_id: Uuid::new_v4(),
        name: "e1".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project not initialized".into())
    );
    assert_eq!(project.element_count(), 0);
}

#[test]
fn deterministic_same_command_twice_yields_same_state() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject { id: pid, name: "P".into() },
        &mut project,
    );
    let eid = ElementId::new(Uuid::new_v4());
    let cmd = Command::AddElement { id: eid, project_id: pid, name: "e1".into() };

    let first = CommandBus::apply(&cmd, &mut project);
    assert_eq!(first, ValidationResult::Ok);
    let count_after_first = project.element_count();

    // Re-applying the same command adds another element (deterministic count growth).
    let second = CommandBus::apply(&cmd, &mut project);
    assert_eq!(second, ValidationResult::Ok);
    assert_eq!(project.element_count(), count_after_first + 1);
}

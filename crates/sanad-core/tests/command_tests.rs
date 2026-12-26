use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::model::Project;
use uuid::Uuid;

#[test]
fn invalid_create_project_does_not_mutate() {
    let mut project = Project::new("existing".into());
    let cmd = Command::CreateProject { name: "".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project name must not be empty".into())
    );
    assert_eq!(project.name, "existing");
    assert_eq!(project.element_count(), 0);
}

#[test]
fn valid_create_project_resets_state() {
    let mut project = Project::new("old".into());
    let cmd = Command::CreateProject { name: "new".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(result, ValidationResult::Ok);
    assert_eq!(project.name, "new");
    assert_eq!(project.element_count(), 0);
}

#[test]
fn add_element_increments_count() {
    let mut project = Project::new("P".into());
    let pid = project.id;
    let cmd = Command::AddElement { project_id: pid, name: "e1".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(result, ValidationResult::Ok);
    assert_eq!(project.element_count(), 1);
}

#[test]
fn add_element_wrong_project_id_rejected_without_mutation() {
    let mut project = Project::new("P".into());
    let cmd = Command::AddElement { project_id: Uuid::new_v4(), name: "e1".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(result, ValidationResult::Invalid("project id mismatch".into()));
    assert_eq!(project.element_count(), 0);
}

#[test]
fn add_element_empty_name_rejected_without_mutation() {
    let mut project = Project::new("P".into());
    let pid = project.id;
    let cmd = Command::AddElement { project_id: pid, name: "".into() };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("element name must not be empty".into())
    );
    assert_eq!(project.element_count(), 0);
}

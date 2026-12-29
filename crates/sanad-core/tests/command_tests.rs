use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::model::{ElementId, Project};
use uuid::Uuid;

#[test]
fn invalid_create_project_does_not_mutate() {
    let mut project = Project::empty();
    let cmd = Command::CreateProject {
        id: Uuid::new_v4(),
        name: "".into(),
    };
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
    let cmd = Command::CreateProject {
        id,
        name: "new".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(result, ValidationResult::Ok);
    assert!(project.is_initialized());
    assert_eq!(project.id(), id);
    assert_eq!(project.name(), "new");
    assert_eq!(project.element_count(), 0);
}

#[test]
fn create_project_with_nil_id_rejected_without_mutation() {
    let mut project = Project::empty();
    let cmd = Command::CreateProject {
        id: Uuid::nil(),
        name: "new".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project id must not be nil".into())
    );
    assert!(!project.is_initialized());
    assert_eq!(project.element_count(), 0);
}

#[test]
fn add_element_with_nil_element_id_rejected_without_mutation() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
        &mut project,
    );
    let cmd = Command::AddElement {
        id: ElementId::new(Uuid::nil()),
        project_id: pid,
        name: "e1".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("element id must not be nil".into())
    );
    assert_eq!(project.element_count(), 0);
}

#[test]
fn add_element_with_nil_project_id_rejected_without_mutation() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
        &mut project,
    );
    let cmd = Command::AddElement {
        id: ElementId::new(Uuid::new_v4()),
        project_id: Uuid::nil(),
        name: "e1".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project id must not be nil".into())
    );
    assert_eq!(project.element_count(), 0);
}

#[test]
fn create_project_on_initialized_project_rejected_without_mutation() {
    let mut project = Project::empty();
    let id = Uuid::new_v4();
    let cmd = Command::CreateProject {
        id,
        name: "first".into(),
    };
    assert_eq!(CommandBus::apply(&cmd, &mut project), ValidationResult::Ok);

    let second_id = Uuid::new_v4();
    let cmd2 = Command::CreateProject {
        id: second_id,
        name: "second".into(),
    };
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
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
        &mut project,
    );
    let eid = ElementId::new(Uuid::new_v4());
    let cmd = Command::AddElement {
        id: eid,
        project_id: pid,
        name: "e1".into(),
    };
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
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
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
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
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
fn deterministic_command_applied_to_identical_projects_yields_identical_state() {
    let pid = Uuid::new_v4();
    let eid = ElementId::new(Uuid::new_v4());
    let cmd = Command::AddElement {
        id: eid,
        project_id: pid,
        name: "e1".into(),
    };

    let make_project = || {
        let mut p = Project::empty();
        CommandBus::apply(
            &Command::CreateProject {
                id: pid,
                name: "P".into(),
            },
            &mut p,
        );
        p
    };

    let mut first = make_project();
    let mut second = make_project();

    let r1 = CommandBus::apply(&cmd, &mut first);
    let r2 = CommandBus::apply(&cmd, &mut second);

    assert_eq!(r1, ValidationResult::Ok);
    assert_eq!(r2, ValidationResult::Ok);
    assert_eq!(first.element_count(), second.element_count());
    assert_eq!(first.elements()[0].id(), second.elements()[0].id());
    assert_eq!(first.elements()[0].name(), second.elements()[0].name());
}

#[test]
fn replaying_add_element_is_idempotent() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
        &mut project,
    );
    let eid = ElementId::new(Uuid::new_v4());
    let cmd = Command::AddElement {
        id: eid,
        project_id: pid,
        name: "e1".into(),
    };

    let first = CommandBus::apply(&cmd, &mut project);
    assert_eq!(first, ValidationResult::Ok);
    assert_eq!(project.element_count(), 1);

    let second = CommandBus::apply(&cmd, &mut project);
    assert_eq!(second, ValidationResult::Ok);
    assert_eq!(project.element_count(), 1);
    assert_eq!(project.elements()[0].id(), eid);
}

#[test]
fn reusing_element_id_with_different_name_rejected_without_mutation() {
    let mut project = Project::empty();
    let pid = Uuid::new_v4();
    CommandBus::apply(
        &Command::CreateProject {
            id: pid,
            name: "P".into(),
        },
        &mut project,
    );
    let eid = ElementId::new(Uuid::new_v4());

    let first = CommandBus::apply(
        &Command::AddElement {
            id: eid,
            project_id: pid,
            name: "alpha".into(),
        },
        &mut project,
    );
    assert_eq!(first, ValidationResult::Ok);
    assert_eq!(project.element_count(), 1);

    let second = CommandBus::apply(
        &Command::AddElement {
            id: eid,
            project_id: pid,
            name: "beta".into(),
        },
        &mut project,
    );
    assert_eq!(
        second,
        ValidationResult::Invalid("element id already exists".into())
    );
    assert_eq!(project.element_count(), 1);
    assert_eq!(project.elements()[0].name(), "alpha");
}

#[test]
fn create_project_whitespace_name_rejected_without_mutation() {
    let mut project = Project::empty();
    let cmd = Command::CreateProject {
        id: Uuid::from_u128(1),
        name: "   ".into(),
    };
    let result = CommandBus::apply(&cmd, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project name must not be empty".into())
    );
    assert_eq!(project, Project::empty());
}

fn project_with_element() -> (Project, Uuid, ElementId) {
    let mut project = Project::empty();
    let pid = Uuid::from_u128(1);
    let eid = ElementId::new(Uuid::from_u128(101));
    assert_eq!(
        CommandBus::apply(
            &Command::CreateProject {
                id: pid,
                name: "Sanad".into()
            },
            &mut project
        ),
        ValidationResult::Ok
    );
    assert_eq!(
        CommandBus::apply(
            &Command::AddElement {
                id: eid,
                project_id: pid,
                name: "Wall".into()
            },
            &mut project
        ),
        ValidationResult::Ok
    );
    (project, pid, eid)
}

#[test]
fn rename_project_trims_and_stores_name() {
    let (mut project, pid, _) = project_with_element();
    let result = CommandBus::apply(
        &Command::RenameProject {
            name: "  برج النيل  ".into(),
        },
        &mut project,
    );
    assert_eq!(result, ValidationResult::Ok);
    assert_eq!(project.name(), "برج النيل");
    assert_eq!(project.id(), pid);
    assert_eq!(project.element_count(), 1);
}

#[test]
fn rename_project_whitespace_rejected_without_mutation() {
    let (mut project, _, _) = project_with_element();
    let before = project.clone();
    let result = CommandBus::apply(&Command::RenameProject { name: "   ".into() }, &mut project);
    assert_eq!(
        result,
        ValidationResult::Invalid("project name must not be empty".into())
    );
    assert_eq!(project, before);
}

#[test]
fn rename_project_before_init_rejected_without_mutation() {
    let mut project = Project::empty();
    let result = CommandBus::apply(
        &Command::RenameProject {
            name: "Sanad".into(),
        },
        &mut project,
    );
    assert_eq!(
        result,
        ValidationResult::Invalid("project not initialized".into())
    );
    assert_eq!(project, Project::empty());
}

#[test]
fn rename_element_trims_and_keeps_id_and_order() {
    let (mut project, pid, eid) = project_with_element();
    let second = ElementId::new(Uuid::from_u128(102));
    CommandBus::apply(
        &Command::AddElement {
            id: second,
            project_id: pid,
            name: "Column".into(),
        },
        &mut project,
    );
    let result = CommandBus::apply(
        &Command::RenameElement {
            id: eid,
            name: "  جدار  ".into(),
        },
        &mut project,
    );
    assert_eq!(result, ValidationResult::Ok);
    assert_eq!(project.elements()[0].id(), eid);
    assert_eq!(project.elements()[0].name(), "جدار");
    assert_eq!(project.elements()[1].id(), second);
}

#[test]
fn rename_element_missing_rejected_without_mutation() {
    let (mut project, _, _) = project_with_element();
    let before = project.clone();
    let result = CommandBus::apply(
        &Command::RenameElement {
            id: ElementId::new(Uuid::from_u128(999)),
            name: "Ghost".into(),
        },
        &mut project,
    );
    assert_eq!(
        result,
        ValidationResult::Invalid("element not found".into())
    );
    assert_eq!(project, before);
}

#[test]
fn rename_element_whitespace_and_nil_and_uninitialized_rejected() {
    let (mut project, _, eid) = project_with_element();
    let before = project.clone();
    assert_eq!(
        CommandBus::apply(
            &Command::RenameElement {
                id: eid,
                name: "  ".into()
            },
            &mut project
        ),
        ValidationResult::Invalid("element name must not be empty".into())
    );
    assert_eq!(
        CommandBus::apply(
            &Command::RenameElement {
                id: ElementId::new(Uuid::nil()),
                name: "X".into()
            },
            &mut project
        ),
        ValidationResult::Invalid("element id must not be nil".into())
    );
    assert_eq!(project, before);

    let mut empty = Project::empty();
    assert_eq!(
        CommandBus::apply(
            &Command::RenameElement {
                id: eid,
                name: "X".into()
            },
            &mut empty
        ),
        ValidationResult::Invalid("project not initialized".into())
    );
    assert_eq!(empty, Project::empty());
}

#[test]
fn remove_element_removes_only_that_element_preserving_order() {
    let (mut project, pid, eid) = project_with_element();
    for (n, name) in [(102_u128, "Column"), (103, "Beam")] {
        CommandBus::apply(
            &Command::AddElement {
                id: ElementId::new(Uuid::from_u128(n)),
                project_id: pid,
                name: name.into(),
            },
            &mut project,
        );
    }
    let result = CommandBus::apply(&Command::RemoveElement { id: eid }, &mut project);
    assert_eq!(result, ValidationResult::Ok);
    let names: Vec<&str> = project.elements().iter().map(|e| e.name()).collect();
    assert_eq!(names, ["Column", "Beam"]);
}

#[test]
fn remove_element_missing_nil_and_uninitialized_rejected_without_mutation() {
    let (mut project, _, eid) = project_with_element();
    let before = project.clone();
    assert_eq!(
        CommandBus::apply(
            &Command::RemoveElement {
                id: ElementId::new(Uuid::from_u128(999))
            },
            &mut project
        ),
        ValidationResult::Invalid("element not found".into())
    );
    assert_eq!(
        CommandBus::apply(
            &Command::RemoveElement {
                id: ElementId::new(Uuid::nil())
            },
            &mut project
        ),
        ValidationResult::Invalid("element id must not be nil".into())
    );
    assert_eq!(project, before);

    let mut empty = Project::empty();
    assert_eq!(
        CommandBus::apply(&Command::RemoveElement { id: eid }, &mut empty),
        ValidationResult::Invalid("project not initialized".into())
    );
    assert_eq!(empty, Project::empty());
}

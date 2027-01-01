use sanad_core::command::{Command, ValidationResult};
use sanad_core::history::CommandHistory;
use sanad_core::model::{ElementId, Project};
use uuid::Uuid;

const PROJECT_ID: Uuid = Uuid::from_u128(1);
const PROJECT_ID_2: Uuid = Uuid::from_u128(2);
const ELEMENT_1: u128 = 101;
const ELEMENT_2: u128 = 102;
const ELEMENT_3: u128 = 103;

fn create() -> Command {
    Command::CreateProject {
        id: PROJECT_ID,
        name: "Sanad".into(),
    }
}

fn add(element: u128, name: &str) -> Command {
    Command::AddElement {
        id: ElementId::new(Uuid::from_u128(element)),
        project_id: PROJECT_ID,
        name: name.into(),
    }
}

fn history_with_project() -> CommandHistory {
    let mut history = CommandHistory::new();
    assert_eq!(history.execute(&create()), ValidationResult::Ok);
    history
}

#[test]
fn execute_create_and_add_then_undo_twice_returns_to_empty() {
    let mut history = history_with_project();
    assert_eq!(
        history.execute(&add(ELEMENT_1, "Wall")),
        ValidationResult::Ok
    );
    assert!(history.undo());
    assert_eq!(history.project().element_count(), 0);
    assert!(history.project().is_initialized());
    assert!(history.undo());
    assert_eq!(history.project(), &Project::empty());
    assert!(!history.can_undo());
}

#[test]
fn undo_add_element_removes_only_that_element() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    history.execute(&add(ELEMENT_2, "Column"));
    assert!(history.undo());
    let names: Vec<&str> = history
        .project()
        .elements()
        .iter()
        .map(|e| e.name())
        .collect();
    assert_eq!(names, ["Wall"]);
}

#[test]
fn redo_restores_element_with_same_id_and_order() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    history.execute(&add(ELEMENT_2, "Column"));
    assert!(history.undo());
    assert!(history.undo());
    assert!(history.redo());
    assert!(history.redo());
    let ids: Vec<Uuid> = history
        .project()
        .elements()
        .iter()
        .map(|e| e.id().value())
        .collect();
    assert_eq!(
        ids,
        [Uuid::from_u128(ELEMENT_1), Uuid::from_u128(ELEMENT_2)]
    );
}

#[test]
fn undo_at_start_is_noop_and_returns_false() {
    let mut history = CommandHistory::new();
    assert!(!history.undo());
    assert_eq!(history.project(), &Project::empty());
}

#[test]
fn redo_at_end_is_noop_and_returns_false() {
    let mut history = history_with_project();
    let before = history.project().clone();
    assert!(!history.redo());
    assert_eq!(history.project(), &before);
}

#[test]
fn repeated_undo_past_boundary_does_not_mutate() {
    let mut history = history_with_project();
    assert!(history.undo());
    assert!(!history.undo());
    assert!(!history.undo());
    assert_eq!(history.project(), &Project::empty());
    // Redo is still available after boundary undos.
    assert!(history.can_redo());
    assert!(history.redo());
    assert!(history.project().is_initialized());
}

#[test]
fn invalid_command_creates_no_history_entry() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    let invalid = add(ELEMENT_1, "Different name");
    assert!(matches!(
        history.execute(&invalid),
        ValidationResult::Invalid(_)
    ));
    // Undo undoes the valid add, proving the invalid command left no entry.
    assert!(history.undo());
    assert_eq!(history.project().element_count(), 0);
}

#[test]
fn invalid_command_preserves_redo_stack() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    assert!(history.undo());
    let invalid = Command::AddElement {
        id: ElementId::new(Uuid::from_u128(ELEMENT_2)),
        project_id: PROJECT_ID_2,
        name: "Beam".into(),
    };
    assert!(matches!(
        history.execute(&invalid),
        ValidationResult::Invalid(_)
    ));
    assert!(history.can_redo());
    assert!(history.redo());
    assert_eq!(history.project().element_count(), 1);
}

#[test]
fn idempotent_add_element_replay_creates_no_history_entry() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    assert_eq!(
        history.execute(&add(ELEMENT_1, "Wall")),
        ValidationResult::Ok
    );
    assert_eq!(history.project().element_count(), 1);
    // One undo removes the element entirely; no no-op entry in between.
    assert!(history.undo());
    assert_eq!(history.project().element_count(), 0);
}

#[test]
fn idempotent_replay_preserves_redo_stack() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    history.execute(&add(ELEMENT_2, "Column"));
    assert!(history.undo());
    // Replay of the still-present element is a no-op.
    assert_eq!(
        history.execute(&add(ELEMENT_1, "Wall")),
        ValidationResult::Ok
    );
    assert!(history.can_redo());
    assert!(history.redo());
    assert_eq!(history.project().element_count(), 2);
}

#[test]
fn new_command_after_undo_clears_redo() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    assert!(history.undo());
    assert!(history.can_redo());
    history.execute(&add(ELEMENT_2, "Column"));
    assert!(!history.can_redo());
    assert!(!history.redo());
    assert_eq!(history.project().elements()[0].name(), "Column");
}

#[test]
fn undo_create_project_then_create_with_new_id_clears_redo() {
    let mut history = history_with_project();
    assert!(history.undo());
    assert_eq!(history.project(), &Project::empty());
    assert!(history.can_redo());
    let recreate = Command::CreateProject {
        id: PROJECT_ID_2,
        name: "Branched".into(),
    };
    assert_eq!(history.execute(&recreate), ValidationResult::Ok);
    assert_eq!(history.project().id(), PROJECT_ID_2);
    assert!(!history.can_redo());
}

#[test]
fn can_undo_can_redo_track_stack_state() {
    let mut history = CommandHistory::new();
    assert!(!history.can_undo() && !history.can_redo());
    history.execute(&create());
    assert!(history.can_undo() && !history.can_redo());
    history.execute(&add(ELEMENT_1, "Wall"));
    assert!(history.can_undo() && !history.can_redo());
    assert!(history.undo());
    assert!(history.can_undo() && history.can_redo());
    assert!(history.undo());
    assert!(!history.can_undo() && history.can_redo());
    assert!(history.redo());
    assert!(history.can_undo() && history.can_redo());
    assert!(history.redo());
    assert!(history.can_undo() && !history.can_redo());
}

#[test]
fn execute_invalid_does_not_mutate_project() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    let before = history.project().clone();
    let invalid = Command::CreateProject {
        id: PROJECT_ID_2,
        name: "Again".into(),
    };
    assert!(matches!(
        history.execute(&invalid),
        ValidationResult::Invalid(_)
    ));
    assert_eq!(history.project(), &before);
}

#[test]
fn deterministic_history_same_commands_same_states() {
    let script: Vec<Command> = vec![
        create(),
        add(ELEMENT_1, "Wall"),
        add(ELEMENT_2, "Column"),
        add(ELEMENT_3, "Beam"),
    ];
    let mut a = CommandHistory::new();
    let mut b = CommandHistory::new();
    for command in &script {
        assert_eq!(a.execute(command), b.execute(command));
        assert_eq!(a.project(), b.project());
    }
    assert_eq!(a.undo(), b.undo());
    assert_eq!(a.project(), b.project());
    assert_eq!(a.undo(), b.undo());
    assert_eq!(a.project(), b.project());
    assert_eq!(a.redo(), b.redo());
    assert_eq!(a.project(), b.project());
    assert_eq!(a.can_undo(), b.can_undo());
    assert_eq!(a.can_redo(), b.can_redo());
}

#[test]
fn undo_redo_round_trip_preserves_serialized_state() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    history.execute(&add(ELEMENT_2, "Column"));
    let serialized_before = serde_json::to_string(history.project()).unwrap();
    assert!(history.undo());
    assert!(history.undo());
    assert!(history.redo());
    assert!(history.redo());
    let serialized_after = serde_json::to_string(history.project()).unwrap();
    assert_eq!(serialized_before, serialized_after);
    // And the restored state still round-trips through deserialization.
    let restored: Project = serde_json::from_str(&serialized_after).unwrap();
    assert_eq!(&restored, history.project());
}

#[test]
fn rename_project_undo_redo_restores_names() {
    let mut history = history_with_project();
    let rename = Command::RenameProject {
        name: "برج".into()
    };
    assert_eq!(history.execute(&rename), ValidationResult::Ok);
    assert_eq!(history.project().name(), "برج");
    assert!(history.undo());
    assert_eq!(history.project().name(), "Sanad");
    assert!(history.redo());
    assert_eq!(history.project().name(), "برج");
}

#[test]
fn rename_element_and_remove_undo_restores_exact_state() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    history.execute(&add(ELEMENT_2, "Column"));
    let rename = Command::RenameElement {
        id: ElementId::new(Uuid::from_u128(ELEMENT_1)),
        name: "جدار".into(),
    };
    assert_eq!(history.execute(&rename), ValidationResult::Ok);
    assert_eq!(history.project().elements()[0].name(), "جدار");
    let before_remove = history.project().clone();
    let remove = Command::RemoveElement {
        id: ElementId::new(Uuid::from_u128(ELEMENT_1)),
    };
    assert_eq!(history.execute(&remove), ValidationResult::Ok);
    assert_eq!(history.project().element_count(), 1);
    // Undo of remove restores the element with same id, name, and position.
    assert!(history.undo());
    assert_eq!(history.project(), &before_remove);
    assert!(history.redo());
    assert_eq!(history.project().element_count(), 1);
    assert_eq!(
        history.project().elements()[0].id().value(),
        Uuid::from_u128(ELEMENT_2)
    );
    // Undo remove, then undo rename.
    assert!(history.undo());
    assert!(history.undo());
    assert_eq!(history.project().elements()[0].name(), "Wall");
}

#[test]
fn invalid_rename_and_remove_preserve_state_and_redo() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    history.execute(&add(ELEMENT_2, "Column"));
    assert!(history.undo()); // redo now restores Column
    let before = history.project().clone();
    for invalid in [
        Command::RenameProject { name: "  ".into() },
        Command::RenameElement {
            id: ElementId::new(Uuid::from_u128(999)),
            name: "Ghost".into(),
        },
        Command::RemoveElement {
            id: ElementId::new(Uuid::from_u128(999)),
        },
    ] {
        assert!(matches!(
            history.execute(&invalid),
            ValidationResult::Invalid(_)
        ));
        assert_eq!(history.project(), &before);
        assert!(history.can_redo());
    }
    assert!(history.redo());
    assert_eq!(history.project().element_count(), 2);
}

#[test]
fn rename_to_same_name_is_noop_and_preserves_redo() {
    let mut history = history_with_project();
    history.execute(&add(ELEMENT_1, "Wall"));
    assert!(history.undo()); // redo restores Wall; project name is Sanad
    assert_eq!(
        history.execute(&Command::RenameProject {
            name: "  Sanad  ".into()
        }),
        ValidationResult::Ok
    );
    assert!(history.can_redo());
    assert!(history.redo());
    assert_eq!(history.project().element_count(), 1);
    // Same-name element rename also creates no entry: one undo removes Wall.
    assert_eq!(
        history.execute(&Command::RenameElement {
            id: ElementId::new(Uuid::from_u128(ELEMENT_1)),
            name: "Wall".into()
        }),
        ValidationResult::Ok
    );
    assert!(history.undo());
    assert_eq!(history.project().element_count(), 0);
}

// SA-094: atomic batch is one undo step; a failing batch changes nothing.
#[test]
fn execute_batch_is_atomic_and_one_undo_step() {
    let mut history = history_with_project();
    assert_eq!(
        history.execute_batch(&[add(ELEMENT_1, "Wall"), add(ELEMENT_2, "Column")]),
        ValidationResult::Ok
    );
    assert_eq!(history.project().element_count(), 2);
    assert!(history.undo());
    assert_eq!(history.project().element_count(), 0);
    assert!(history.redo());
    assert_eq!(history.project().element_count(), 2);
    // Duplicate id inside the batch: whole batch rejected, no mutation.
    let before = history.project().clone();
    let result = history.execute_batch(&[add(ELEMENT_3, "Beam"), add(ELEMENT_3, "Beam 2")]);
    assert!(matches!(result, ValidationResult::Invalid(_)));
    assert_eq!(history.project(), &before);
    // Empty batch rejected; undo still undoes the good batch only.
    assert!(matches!(
        history.execute_batch(&[]),
        ValidationResult::Invalid(_)
    ));
    assert!(history.undo());
    assert_eq!(history.project().element_count(), 0);
}

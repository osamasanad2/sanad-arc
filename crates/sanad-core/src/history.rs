use crate::command::{Command, CommandBus, ValidationResult};
use crate::model::Project;

/// One reversible step: the command that was executed plus the exact
/// project snapshot to restore (`before` on the undo stack, `after` on
/// the redo stack). The snapshot is the source of truth for restoration;
/// the command is kept for labels/audit (UI, future SEVC).
#[derive(Debug, Clone, PartialEq)]
struct HistoryEntry {
    commands: Vec<Command>,
    snapshot: Project,
}

/// Session history layer above the stateless [`CommandBus`], owning the
/// project (SA-005 design). Every mutation still goes through the single
/// `CommandBus::apply` validation path; history only records snapshots.
///
/// Semantics:
/// - Invalid command: no entry, project unchanged, redo stack preserved.
/// - Idempotent replay / no-op (state unchanged after apply): no entry,
///   redo stack preserved, returns `Ok`.
/// - State-changing execute: pushes an undo entry and clears redo. This is
///   the only redo-clearing event.
/// - `undo`/`redo` at a boundary return `false` and mutate nothing.
///
/// History is not serialized in M2 (persistence is M5/SEVC) and has no
/// capacity cap; unbounded growth is a known limitation.
#[derive(Debug, Clone)]
pub struct CommandHistory {
    project: Project,
    undo: Vec<HistoryEntry>,
    redo: Vec<HistoryEntry>,
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandHistory {
    /// Start from an uninitialized project (`Project::empty()`).
    pub fn new() -> Self {
        Self {
            project: Project::empty(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Read-only access to the current project; no `&mut` escape, so all
    /// mutation goes through [`CommandHistory::execute`].
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Execute a command through the Command Bus, recording history only
    /// if the command is valid and actually changes state.
    pub fn execute(&mut self, command: &Command) -> ValidationResult {
        let before = self.project.clone();
        let result = CommandBus::apply(command, &mut self.project);
        if result != ValidationResult::Ok {
            // Bus guarantees no mutation on Invalid; keep redo intact.
            debug_assert_eq!(self.project, before);
            return result;
        }
        if self.project == before {
            // Idempotent replay / no-op: undo must undo the last change.
            return result;
        }
        self.undo.push(HistoryEntry {
            commands: vec![command.clone()],
            snapshot: before,
        });
        self.redo.clear();
        result
    }

    /// SA-094: execute a batch atomically as ONE history step (e.g.
    /// Push/Pull on a shared component type = clone type + change type
    /// + resize). Every command goes through the same Command Bus on a
    /// candidate clone; any Invalid leaves the project, undo and redo
    /// stacks untouched. A no-op batch records no entry.
    pub fn execute_batch(&mut self, commands: &[Command]) -> ValidationResult {
        if commands.is_empty() {
            return ValidationResult::Invalid(
                "command.batch_empty: batch requires at least one command".into(),
            );
        }
        let before = self.project.clone();
        let mut candidate = self.project.clone();
        for command in commands {
            let result = CommandBus::apply(command, &mut candidate);
            if result != ValidationResult::Ok {
                return result;
            }
        }
        if candidate == before {
            return ValidationResult::Ok;
        }
        self.project = candidate;
        self.undo.push(HistoryEntry {
            commands: commands.to_vec(),
            snapshot: before,
        });
        self.redo.clear();
        ValidationResult::Ok
    }

    /// Restore the exact state before the last state-changing command.
    /// Returns `false` at the boundary without mutating anything.
    pub fn undo(&mut self) -> bool {
        let Some(entry) = self.undo.pop() else {
            return false;
        };
        let after = std::mem::replace(&mut self.project, entry.snapshot);
        self.redo.push(HistoryEntry {
            commands: entry.commands,
            snapshot: after,
        });
        true
    }

    /// Restore the exact state after the last undone command, including
    /// element UUIDs and order. Returns `false` at the boundary without
    /// mutating anything.
    pub fn redo(&mut self) -> bool {
        let Some(entry) = self.redo.pop() else {
            return false;
        };
        let before = std::mem::replace(&mut self.project, entry.snapshot);
        self.undo.push(HistoryEntry {
            commands: entry.commands,
            snapshot: before,
        });
        true
    }

    /// Dry-run a batch of commands (e.g. an AI proposal) against a clone
    /// of the current project through the same Command Bus. Mutates
    /// nothing — neither project nor history. Each result corresponds to
    /// the command at the same index; a failed command leaves the clone
    /// unchanged, so later commands are judged without it. The human
    /// approves by executing the batch for real via [`Self::execute`].
    pub fn dry_run(&self, commands: &[Command]) -> Vec<ValidationResult> {
        let mut candidate = self.project.clone();
        commands
            .iter()
            .map(|command| CommandBus::apply(command, &mut candidate))
            .collect()
    }

    /// Replace the project with an already-validated one (SA-018 local
    /// save / file import) and reset history: undo must not cross a load.
    /// Callers obtain `project` through core deserialization, which runs
    /// `Project::validate` — never construct it unchecked.
    pub fn load(&mut self, project: Project) {
        self.project = project;
        self.undo.clear();
        self.redo.clear();
    }

    /// Reset to the uninitialized empty project, clearing history.
    pub fn clear(&mut self) {
        self.load(Project::empty());
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

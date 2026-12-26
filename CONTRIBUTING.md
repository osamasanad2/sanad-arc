# Contributing to Sanad Arc

Sanad Arc is at the initial documentation/bootstrap stage. Follow [AGENTS.md](AGENTS.md), the authoritative project constitution, before starting work.

## Start a task

1. Read `AGENTS.md`, root `HANDOFF.md`, and the relevant `docs/development/tasks/SA-XXX.md` record.
2. Inspect Git branch and working tree before changing anything. Continue existing work; do not recreate or overwrite it.
3. Assign a unique task ID (`SA-001`, `SA-002`, ...), create or update its task record, and agree on objective and acceptance criteria.
4. Obtain owner approval for changes and consequential commands when required by the approval gate.

## Branches and Pull Requests

- The initial owner-approved baseline may establish `main` once.
- All subsequent work uses a dedicated task branch, for example `task/SA-042-short-description`.
- Do not push directly to `main`; submit a Pull Request for integration.
- Never force-push or overwrite history. Do not merge without owner approval.
- Parallel tasks use separate branches and, where useful, isolated Git worktrees. Only one agent may push to a given task branch at a time. Sequential handoffs preserve the same branch and task record.

## Engineering and safety

- Route human and AI changes through the shared typed Command Bus.
- Keep authoritative engineering calculations in deterministic Sanad Core code or an explicitly integrated, verified specialist solver. LLMs do not perform engineering math.
- Unsupported calculations/clauses return `NotImplemented`. Do not invent equations, standards, APIs, or completed capabilities.
- Preserve units, provenance, validation status, tenant boundaries, and stable UUIDs as required by `AGENTS.md`.
- Never commit credentials, tokens, `.env` files, or private customer/project data.

## Tests and documentation

- Run relevant checks for the changed code and report the commands and actual results. Do not claim unrun checks passed.
- For documentation-only work, check links and consistency; do not imply application tests ran.
- Update both root `HANDOFF.md` and the assigned task record at handoff. The project-level coordinator owns `HANDOFF.md`; task agents own their individual records.
- Record files changed, incomplete work, risks, next action, push status, and approval status.

## Commits

Use a concise conventional-style subject, such as `docs: clarify command bus boundary` or `feat(core): validate project commands`. Keep commits focused and include only reviewed task files.

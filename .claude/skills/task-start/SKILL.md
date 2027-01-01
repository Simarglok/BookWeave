---
name: task-start
description: Start a BookWeave task - issue, readiness, branch - before any edit. Use when the owner gives a new task or a session is told to work on an issue.
argument-hint: "[issue number or description]"
---

# Start a task

Rules: [workflow](../../../docs/workflow.md). Input: `$ARGUMENTS`.

The coordinator does steps 1 and 2 and then [starts a worker](../../../docs/workflow.md#starting-a-worker). A worker, or a session the owner told to do the task itself, does all steps.

1. **Issue.** With a number: `gh issue view N`. Without one: search for a duplicate, then `gh issue create` with the headings of `.github/ISSUE_TEMPLATE/task.yml`, one `area:*` and one `status:*` label.
2. **Ready?** One result, at most three components, criteria an agent can check, nothing open in "Blocked by". Too big: split it into issues. Something is missing or contradicts a decision: ask with options.
3. **Not taken?** No remote branch or pull request for the number: `git ls-remote --heads origin "feature/N-*"`, `gh pr list --search N`.
4. **Branch.** Check `pwd`: your own worktree, never `~/Git/BookWeave`. `git fetch origin`, then `git switch -c feature/N-slug --no-track origin/main`.
5. **Status.** `gh issue edit N --remove-label status:ready --add-label status:in-progress`. In Orca: `orca worktree set --worktree active --issue N --display-name "#N short title" --workspace-status in-progress`.
6. **Read** the issue's sources, [decisions](../../../docs/decisions.md) and [pitfalls](../../../docs/pitfalls.md), then only the code the task needs.
7. **Work.**
   - Commit and push at every finished step, so that nothing is lost if the session breaks off. Before the pull request a push starts no checks. Name the files, never `git add -A`; the subject starts with `#N`.
   - No request to AO3 or Ficbook unless the issue asks for it. Try things with invented works.
   - Before you start BookWeave: [the owner's Mac](../../../AGENTS.md#the-owners-mac).

Finish with `/task-finish`.

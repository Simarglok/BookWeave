---
name: task-finish
description: Close a BookWeave task whose change is written - checks, independent review, pull request, merge, report. Use when the implementation of the current issue is done.
---

# Finish a task

Rules: [workflow](../../../docs/workflow.md).

1. **Checks** of [AGENTS.md](../../../AGENTS.md#checks), and each acceptance criterion. Write down command and result.
2. **Commit** named files, never `git add -A`. The subject starts with `#N`. Push the branch.
3. **Review** by the `reviewer` agent on the exact base and head ([which effort](../../../docs/workflow.md#review)). Fix the findings and have the fixes reviewed again. A real defect that stays becomes an issue.
4. **Pull request** into `main`: what changed, criteria with their proof, checks, review result, `Closes #N`. Never write "closes" or "fixes" before the number of an issue that stays open.
5. **Update.** `git fetch origin`. If `main` has moved, merge it, look at `git diff origin/main...HEAD --stat`, repeat the checks and push. A conflict that changes your own code needs a new review.
6. **Merge** when all four checks of the last head are green (`Files and format`, `Tests` on ubuntu, windows and macos): `gh pr checks P --watch` ends without an error ("no checks reported" right after a push means: ask again), then as a command of its own `gh pr merge P --merge --match-head-commit SHA`. If the owner asked to look at it first, stop before this step.
7. **After the merge.** Read back that the pull request is merged and the issue closed. Set issues that waited only for this one to `status:ready`. Delete your branch on GitHub.
8. **Clean up** your own worktree: move what is still needed out of `target/`, then `cargo clean`. Orca keeps a workspace that has ignored files.
9. **Report:** done, not done, checks, not verified, new issues. In Orca set the card to `completed`. Then stop: the next task is a new session.

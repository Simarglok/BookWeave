---
name: task-finish
description: Close a BookWeave task whose change is written - checks, independent review, pull request, merge, report. Use when the implementation of the current issue is done.
---

# Finish a task

Rules: [workflow](../../../docs/workflow.md).

1. **Checks** of [AGENTS.md](../../../AGENTS.md#checks), and each acceptance criterion. Write down command and result.
2. **Commit and push** what is left, as in [task-start](../task-start/SKILL.md), step 7.
3. **Review** by the `reviewer` agent on the exact base and head ([which effort](../../../docs/workflow.md#review)). Fix the findings and have the fixes reviewed again. A real defect that stays becomes an issue.
4. **Pull request** into `main`: what changed, criteria with their proof, checks, review result, `Closes #N`. Never write "closes" or "fixes" before the number of an issue that stays open.
5. **Update.** `git fetch origin`. If `main` has moved, merge it, look at `git diff origin/main...HEAD --stat`, repeat the checks and push. A conflict that changes your own code needs a new review.
6. **Merge** when all four checks of the last head are green (`Files and format`, `Tests` on ubuntu, windows and macos). Wait with one blocking command, in the background if it may run too long for your tool: `gh pr checks P --watch`. Do not poll, and do not report before the merge, unless you are blocked. "No checks reported" right after a push means: start it again. Its exit code says nothing about the merge: an error means that a check failed or `gh` could not ask, but 0 only that none failed and none is pending. A cancelled check also gives 0, and GitHub cancels a job for which it found no machine; that is how a red macOS check once got merged (#90). So when it has ended, read the list: `gh pr checks P` has to show all four by name with `pass`. Then merge with a command of its own, never chained to the one before (`&&`, a script): `gh pr merge P --merge --match-head-commit SHA`. If only macOS is red, see [below](#no-macos-machine). If the owner asked to look at it first, stop before this step.
7. **After the merge.** Read back that the pull request is merged and the issue closed. Set issues that waited only for this one to `status:ready`. Delete your branch on GitHub.
8. **Clean up** your own worktree: move what is still needed out of `target/`, then `cargo clean`. Orca keeps a workspace that has ignored files.
9. **Report:** the merged pull request, what is done and not done, decisions you took, checks, what was not verified, new issues, and in one line what misled you, if anything did. In Orca set the card to `completed`. Then stop: the next task is a new session.

## No macOS machine

The rule and its limits: [workflow](../../../docs/workflow.md#when-github-has-no-mac).

1. `gh run view ID` (`gh run list --commit SHA` gives the ID). It counts only when `Tests (macos)` has the error "The job was not acquired by Runner ..." and ran no steps; a notice about capacity may stand beside it. Anything else is a real failure: repair it.
2. `gh run rerun ID --failed`, then wait with `gh run watch ID --exit-status`. Green: merge as usual. Look at the second attempt in the same way: `gh run view ID --attempt 2`.
3. No machine again: your branch must already contain the current `main` (step 5), because GitHub tests the two together. If you have to merge it now, that is a new commit: push it and start again at 1. Otherwise, in your worktree, with SHA the pushed head:

   ```sh
   git worktree add --detach target/scratch/mac-check SHA
   (cd target/scratch/mac-check &&
     export RUSTUP_TOOLCHAIN=$(sed -n 's/^ *RUSTUP_TOOLCHAIN: *//p' .github/workflows/checks.yml) &&
     export CARGO_TARGET_DIR="$PWD/target" &&
     git rev-parse HEAD && test -z "$(git status --porcelain)" && rustc --version &&
     cargo clippy --all-targets --locked -- -D warnings &&
     cargo test --locked --no-fail-fast &&
     cargo build --release --locked)
   ```

4. All passed: `gh pr comment P --body-file FILE` with the links to both attempts, SHA, the compiler, the commands and the result of each, without details of the Mac such as names or paths. Then merge with `--match-head-commit SHA`; the other three checks must be green. Any failure here is a real failure.
5. `git worktree remove --force target/scratch/mac-check`.

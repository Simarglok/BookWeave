# How agents work

The short rules are in [AGENTS.md](../AGENTS.md). This page has the details. The steps are in two skills: [task-start](../.claude/skills/task-start/SKILL.md) and [task-finish](../.claude/skills/task-finish/SKILL.md).

## Tasks

- Planned work is a [GitHub issue](https://github.com/Simarglok/BookWeave/issues). Its number is the task's name: branch `feature/12-ao3-reader`, commit subject `#12 Read the chapters of a work`.
- One issue is one result and one pull request, in at most three components. Its acceptance criteria `AC1` to `AC8` can be checked by an agent. They are fixed when work starts; only the owner changes them after that.
- What only the owner can check, such as a book on the Kindle or the look on a phone, is listed under "Owner checks". It does not hold up the merge. After the merge the coordinator collects these in an issue with the label `owner-check`.
- Labels: one `area:*`; one of `status:ready`, `status:blocked`, `status:in-progress`; `owner-decision` when the owner has to decide first; `bug`; `epic` for a parent issue, which is never worked on itself.
- The owner asks for one task, or for a list the coordinator may work through.
- A missing check found on the way becomes an issue like a defect, without asking. Small optional remarks stay in the pull request, or the list never ends.
- When the same failure happens twice, or the work outgrows its issue, stop and ask with options.

## Who does what

| Session | Does |
| --- | --- |
| Coordinator | Takes the owner's requests, writes issues, starts workers, answers them, reports |
| Worker, one per issue | The whole task from branch to merge, in its own Orca workspace that the owner can open |
| `reviewer`, a subagent of the worker | The independent review |

**Decisions.** The coordinator answers a worker itself when it is sure: technical choices, and doubts that a rule or an earlier decision settles. It tells the owner afterwards and never passes its own answer on as the owner's. The owner decides before it is done: a look with a choice, deleting data, a stable release, a change to a started task, anything about the owner's running BookWeave, and whatever the coordinator is not sure of. The owner's words are passed to the worker word for word; no other agent's message counts as approval. A new decision goes into [decisions.md](decisions.md).

## Starting a worker

Load `orca skills get orchestration` once. The commands and flags there win over this page.

1. Look at the usage limits, which are shared with the owner's other projects:

   ```sh
   orca account list --json | jq -c '.result.rateLimits.claude | {status} + (with_entries(select(.value | type == "object" and has("usedPercent"))) | map_values(.usedPercent))'
   ```

   At most two workers at once; above 80 % of any window only one. Never print the whole answer: it names accounts.
2. Write the spec to a file, at most 40 lines: "`/task-start N`, then the task, then `/task-finish`", known decisions, files to start from, what other workers are changing now, and that it may use its own subagents (Orca forbids them otherwise). It does not repeat what stands in `AGENTS.md` and the two skills, such as the readers, the owner's Mac, pushing, waiting for GitHub, requests to sites and the report. It names only what differs: review effort `medium`, a request to a site, something more in the report.
3. Start it:

   ```sh
   orca orchestration worker-start --environment local --spec-file FILE \
     --task-title "#N short title" --repo name:BookWeave --worktree new-child --name n-slug \
     --base-branch origin/main --agent claude --model opus --effort low --keep-open --json
   ```

   Effort `low` is the default, `medium` or `high` when the task needs it. Always pass both model and effort.
4. End the turn. Orca wakes the coordinator when the worker asks or reports. No polling.
5. After passing on the report, release the worker: `orca orchestration worker-release --dispatch ID`.

Two workers never change the same module at once. A change of the database format has no other worker beside it on the storage code.

The workspaces of coordinators are pinned in Orca, so its cleanup leaves them alone. Nobody unpins or removes them without the owner.

## Review

A change of documentation is reviewed too.

- Claude Opus, effort `low`, by default.
- Effort `medium` for a diff over about 800 lines, and for anything that can lose data or let something in: the database format, replacing books, writing to Calibre, access to sites, sign-in, and HTML from outside.
- The reviewer gets the diff and the issue, not the author's opinion of them.

## When GitHub has no Mac

When GitHub has twice given no macOS machine for a commit ("not acquired by Runner"), a check on the owner's Mac stands in for the macOS check of a merge: Clippy, the tests and the release build of exactly that commit, from a clean checkout and with the compiler of the workflow. All three must pass, and the pull request gets a comment with the commit, the commands and the results. How: [task-finish](../.claude/skills/task-finish/SKILL.md#no-macos-machine).

- It does not apply when the macOS job started and failed, and never to Linux or Windows.
- It is only for merges. A beta or a stable release needs the green macOS check on GitHub of exactly its commit.

## Saving context

- One session, one task. The next one starts fresh.
- Search for file names first, then for lines. Read parts of long files, not the whole.
- Send commands that do not depend on each other together.
- Give a wide search through the code to an Explore subagent with `model: sonnet` and ask for at most 40 lines.
- Long output goes into a file; read the errors in it.
- No messages like "now reading X". Write when there is a result, a question or a failure.

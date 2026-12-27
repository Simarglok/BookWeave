# Instructions for agents

BookWeave is a self-hosted service that follows serialized fiction and builds one up-to-date EPUB per work. The first sites are the Archive of Our Own (AO3) and Ficbook. See [README.md](README.md) for the plan.

The way of working is the same as in [BookSplice](https://github.com/Simarglok/BookSplice/blob/main/AGENTS.md). This file is complete for BookWeave: BookSplice's packages, paths and web numbers do not apply here.

Parts marked *planned* do not exist yet. Whoever builds one updates this file in the same pull request.

## Who decides

- **Beta:** agents decide. Commit, push, merge, tag and publish without asking once every check below passes. Then report what changed and what was not verified.
- **Stable:** only with the owner's explicit approval of that release. A finished beta is not permission, and neither is approval of an earlier release. Until then, stop at the published beta and say what the owner should check by hand.
- **A running service:** publishing an image is not permission to install it. Install, update or restart the owner's BookWeave, or connect it to the real Calibre library, only when the owner asks for that.
- **[Open decisions](#open-decisions):** the owner. Use the default given there until then.

## Coordinator and workers

- The coordinator splits the work into tasks, gives each worker its scope and its files, checks the results and reports to the owner.
- A worker stays within its task. It reports what changed, what was checked and what was not. Problems outside the task go into the report, not into the diff.
- Two workers do not change the same module at once.
- One agent at a time prepares and publishes a release.

## Branches and versions

- Work on a branch `feature/<name>`: the checks run only there, on `main` and on pull requests. `main` holds the stable code. Run `git fetch` first: another session may have published a newer beta.
- Betas are `X.Y.Z-beta.N` with tag `vX.Y.Z-beta.N`. A stable release is `X.Y.Z` with tag `vX.Y.Z`. After a stable release the next beta starts a new version.
- The first line of releases is `0.1.0`.

## Pull requests and merging

Agents open and merge their own pull requests. What may be merged depends on the target:

| Target | What | Who decides |
| --- | --- | --- |
| Feature branch | Code, tests, notes for the next beta | Agent, after the checks pass |
| `main` | Only instructions for agents, such as `AGENTS.md` | Agent, when the owner asked for the change |
| `main` | Anything else: code, configs, `README.md`, `RELEASE.md` | Owner: this is a stable release, or the setup before the first one |

- Before merging, check the file list of the pull request against this table, and wait for its Checks workflow.
- Merge with a merge commit (`gh pr merge --merge`). Never force-push `main` or a shared feature branch.
- Workers branch from the feature branch and open pull requests into it, not into `main`.
- Before starting a new beta, merge `origin/main` into the feature branch.
- After merging, delete your own short-lived branch. Keep the feature branch and other agents' branches.

## Stack

- One Rust program, edition 2021, the same compiler as BookSplice (1.94.0, set in `.github/workflows/checks.yml`). Reason: BookSplice already has an EPUB writer and checker and a reader of AO3 downloads in Rust.
- *Planned:* the program serves the web interface and the API, checks subscriptions in the background and has a CLI and an MCP server. It ships as a Docker image.
- Look in BookSplice before writing something new: `src/pack.rs` (new EPUB), `src/epub.rs` (read, edit, verify), `src/check.rs` (EPUB check), `src/html.rs` (messy HTML to XHTML), `src/webpage.rs` (AO3 details), `src/covers.rs`.
- There is no shared library yet. Copy what is needed and name the source file and commit at the top of the copy. When the same code has to be fixed in both projects, propose moving it to BookCore. The owner decides that.
- Reading AO3 and Ficbook pages stays in BookWeave. Each site is its own module; the rest of the program does not know about its pages.
- Put notices for ported code and for dependencies that require them in `notices/`.

## Checks

Before every push:

1. `cargo fmt --check`
2. `cargo clippy --all-targets --locked -- -D warnings`
3. `cargo test --locked`

Before any release, also:

4. Push, and wait for the green Checks workflow of exactly that commit before tagging.
5. *Planned:* start the image with an empty data folder and with data from the previous release. Both must work.
6. *Planned:* build a book from the test pages, add a chapter, rebuild. The result is one valid EPUB with all chapters, and one Calibre record.

Tests never use the network. A live check of a site is separate, done by hand, with as few requests as possible.

## Releases

Files to change: `Cargo.toml`, then `cargo update --offline -p bookweave`, and the notes: `BETA.md` for a beta, `RELEASE.md` for a stable release, both in English and Russian. `README.md` if features changed.

*Planned:* the image `ghcr.io/simarglok/bookweave` for `linux/amd64` and `linux/arm64`. The first beta sets this up.

**Beta**

1. Commit and push the feature branch, wait for the Checks workflow, build the image from that commit.
2. Create an annotated tag on that commit and push it.
3. Publish the image as `X.Y.Z-beta.N` and `beta`. Never move `latest` for a beta.
4. `gh release create vX.Y.Z-beta.N --prerelease --latest=false --notes-file BETA.md`.

**Stable**, after the owner's approval

1. Start from the last published beta. Nothing but the version, notes and documentation should change after it; other changes need another beta first.
2. Merge `origin/main` into the feature branch, commit "Release BookWeave X.Y.Z", push, wait for the Checks workflow.
3. Open a pull request into `main` and merge it with a merge commit. The tree of `main` must equal the branch.
4. Create the annotated tag `vX.Y.Z` on `main` and push it. Publish the image as `X.Y.Z` and `latest`.
5. `gh release create vX.Y.Z --latest --notes-file RELEASE.md`.
6. Do the checks after publishing. Only then delete the GitHub pre-releases of this version: `gh release delete <tag> --yes`, without `--cleanup-tag`. Their tags stay.

**After publishing:** pull the image by its tag into an empty scratch folder, start it and compare its version. `gh release view` without a tag must show the last stable release as Latest.

## Sites

- Read a site's terms and `robots.txt` before writing or changing its module, and note the date and what applies in the module. If a planned feature conflicts with them, stop and ask the owner.
- Seen in `robots.txt` on 27 December 2026: AO3 disallows `/downloads/` and `/works?`; Ficbook disallows addresses with a query (`/*?*`, with a few exceptions) and `*download*`. AO3 answered 429 after only a few requests. Its terms could not be read that day and still have to be checked.
- One request at a time per site, with a pause between requests. Obey `Retry-After`. After 429, 503 or a block, wait longer each time and show the user that the site is busy.
- Never get around a captcha, a block, a paywall or a login. Do not imitate a browser to hide what the program is. The name in the User-Agent carries no personal data.
- Download only what has changed. Keep the pages you need for development on disk instead of loading them again.
- A page that cannot be read is an error, not an empty chapter or a deleted work.

## Books and data

- One work is one book. Its key is the site and the work's ID there, never the title.
- Build a new EPUB beside the old one, verify it, then replace. If anything fails, the old book stays as it was.
- Never lose text that is already saved. If chapters disappear from the site, keep them and tell the user.
- Change Calibre only through `calibredb` or its Content Server, never through `metadata.db`. Change only the records BookWeave has created or the user has linked.
- The owner's Calibre library is read-only for agents. Test on a new, empty library in `target/scratch`.
- Changes of the database keep existing data. Test them on a copy of data from the previous release.
- Checking subscriptions and building books must work without an AI agent.

## This repository is public

- No text of real works in the repository, tests, issues or pull requests. Write short invented pages that repeat the structure of the site.
- No passwords, cookies, addresses of the home network, or names of family members, their subscriptions or reading lists. Secrets come from the environment or from files outside git.

## UI/UX

- BookWeave shares the look of BookSplice. Its color is violet and its symbol an open book of interwoven threads.
- The interface is in Russian and English. It follows the system language, and the user can choose.
- Consult the `modern-web-guidance` plugin before changing HTML, CSS or browser JavaScript. Use `frontend-design` only for new screens or a redesign.
- Check changes with `chrome-devtools-mcp` at phone and desktop widths. If a plugin is not available, continue without it and say so in the report.
- On phones and tablets, buttons, fields, ticks and links are at least 44 px high. Controls have names for screen readers.
- Use plain words and no technical settings where the program can decide itself.
- MCP answers are short: counts and samples first, long lists only on request.

## Open decisions

The owner decides these. Until then use the default, and build it so that it can be changed.

| Question | Default until decided |
| --- | --- |
| Download updates automatically or by a button, per subscription? | By a button |
| How to tell a corrected chapter from a new one? | By the chapter's ID on the site; a new text under the same ID is a correction |
| What if the author deletes part of the text? | Keep the saved text and tell the user |
| How to keep the reading position and notes after a rebuild? | Keep file names and anchors of unchanged chapters the same; test with Readest and KOReader before promising anything |
| Which Calibre fields are protected from overwriting? | All of them: an update replaces only the EPUB file |

## Where things live

This describes the owner's Mac as of 27 December 2026. Check that a path still exists before relying on it.

| What | Where |
| --- | --- |
| Main checkouts | `~/Git/BookWeave`, `~/Git/BookSplice` |
| Concept of the whole family of apps | `BookEcosystem.md` in the owner's private notes; linked as `Book-Library/` in the coordinator's workspace |
| Scratch files and test libraries | `target/scratch`, not in git |

- `target/`, `dist/` and `data/` are not in git. Removing a worktree deletes its copies for good.
- Before deleting files outside git, look inside, check that no settings or running program points at them, and ask the owner about anything that is not a build result.
- Stop only processes and containers you started yourself.

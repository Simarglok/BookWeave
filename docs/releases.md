# Releases

Users get tagged versions, not `main`. A release is an issue of its own. Its worker does everything on this page: version, notes, pull request, and after the merge the tag, the publishing and the last checks. Only one release runs at a time.

*Planned:* the application for macOS and Windows. How it is packaged and installed has to be decided before the first beta, which adds the steps for publishing it here.

*Planned for later:* the Docker image `ghcr.io/simarglok/bookweave` for `linux/amd64` and `linux/arm64`. Until it exists the steps about the image do not apply.

- Betas are `X.Y.Z-beta.N` with tag `vX.Y.Z-beta.N`, a stable release is `X.Y.Z` with tag `vX.Y.Z`. After a stable release the next beta starts a new version. The first line is `0.1.0`.
- Files to change: `Cargo.toml`, then `cargo update --offline -p bookweave`; the notes in English and Russian, `BETA.md` for a beta and `RELEASE.md` for a stable release; `README.md` if features changed.

## Before any release

1. The [checks](../AGENTS.md#checks), and the green Checks workflow of exactly the commit that gets the tag, macOS included: [the check on the owner's Mac](workflow.md#when-github-has-no-mac) does not count here. If GitHub had no machine, run the job again until it is green.
2. *Planned:* start the application with an empty data folder and with data from the previous release. Both must work.
3. *Planned:* build a book from the test pages, add a chapter, rebuild. The result is one valid EPUB with all chapters, and one Calibre record.
4. `python3 -B tools/licences.py` on the commit that gets the tag, with the compiler that builds the release. It writes the licence texts of the crates, the C code in them and Rust's standard library to `target/licences.txt`, and stops when a licence does not fit or a text is missing. Without this file there is no package. *Planned:* the packaging runs this step itself and puts the file into every package for macOS and Windows.

## Beta

Agents publish a beta when it is ready, without asking.

1. Merge the version and the notes into `main` through a pull request.
2. Put an annotated tag on that commit of `main` and push it.
3. Publish the image as `X.Y.Z-beta.N` and `beta`. Never move `latest` for a beta.
4. `gh release create vX.Y.Z-beta.N --verify-tag --prerelease --latest=false --notes-file BETA.md`
5. Do the checks after publishing. Tell the owner what is new and what to check by hand.

## Stable

Only after the owner has approved this release. A finished beta or an earlier approval is not enough.

1. Start from the last published beta. Only the version, notes and documentation may differ from it; anything else needs another beta first.
2. Make the tag, in one of two ways:
   - **`main` has nothing else since the beta.** Merge the pull request with the version and the notes, wait for the checks of that commit of `main`, put the annotated tag `vX.Y.Z` on it and push the tag.
   - **`main` has moved on.** Make the branch `release/X.Y.Z` from the beta's tag, the one exception to the branch names, and change the version and the notes there. Do not merge `main` into it. After the review push it and run the checks on the branch itself: `gh workflow run checks.yml --ref release/X.Y.Z`. A pull request would test the mix with `main` instead. When that run is green for exactly the last commit (`gh run list --commit SHA`), put the annotated tag on this commit and push the tag. Only then bring the branch into `main` through a pull request.
3. Publish the image as `X.Y.Z` and `latest`.
4. `gh release create vX.Y.Z --verify-tag --latest --notes-file RELEASE.md`
5. Do the checks after publishing. Only then delete the GitHub pre-releases of this version: `gh release delete TAG --yes`, without `--cleanup-tag`. Their tags stay.

## After publishing

- *Planned:* download the published application into an empty scratch folder, start it and compare the version.
- Pull the image by its tag into an empty scratch folder, start it and compare the version.
- `gh release view` without a tag shows the last stable release.
- Publishing is not installing: the owner's own BookWeave is updated only when the owner asks.

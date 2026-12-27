# Releases

Users get tagged versions, not `main`. One agent at a time prepares a release.

*Planned:* the image `ghcr.io/simarglok/bookweave` for `linux/amd64` and `linux/arm64`. The first beta sets it up. Until then the steps about the image do not apply.

- Betas are `X.Y.Z-beta.N` with tag `vX.Y.Z-beta.N`, a stable release is `X.Y.Z` with tag `vX.Y.Z`. After a stable release the next beta starts a new version. The first line is `0.1.0`.
- Files to change: `Cargo.toml`, then `cargo update --offline -p bookweave`; the notes in English and Russian, `BETA.md` for a beta and `RELEASE.md` for a stable release; `README.md` if features changed.

## Before any release

1. The [checks](../AGENTS.md#checks), and the green Checks workflow of exactly the commit that gets the tag.
2. *Planned:* start the image with an empty data folder and with data from the previous release. Both must work.
3. *Planned:* build a book from the test pages, add a chapter, rebuild. The result is one valid EPUB with all chapters, and one Calibre record.

## Beta

Agents publish a beta when it is ready, without asking.

1. Merge the version and the notes into `main` through a pull request.
2. Put an annotated tag on that commit of `main` and push it.
3. Publish the image as `X.Y.Z-beta.N` and `beta`. Never move `latest` for a beta.
4. `gh release create vX.Y.Z-beta.N --prerelease --latest=false --notes-file BETA.md`
5. Do the checks after publishing. Tell the owner what is new and what to check by hand.

## Stable

Only after the owner has approved this release. A finished beta or an earlier approval is not enough.

1. Start from the last published beta. Only the version, notes and documentation may differ from it; anything else needs another beta first. If `main` has moved on, make the branch `release/X.Y.Z` from the beta's tag.
2. Merge the pull request with the version and the notes into `main`. From a `release/` branch: tag its last commit after the green checks, then merge it into `main`.
3. Annotated tag `vX.Y.Z`, image as `X.Y.Z` and `latest`.
4. `gh release create vX.Y.Z --latest --notes-file RELEASE.md`
5. Do the checks after publishing. Only then delete the GitHub pre-releases of this version: `gh release delete TAG --yes`, without `--cleanup-tag`. Their tags stay.

## After publishing

- Pull the image by its tag into an empty scratch folder, start it and compare the version.
- `gh release view` without a tag shows the last stable release.
- Publishing is not installing: the owner's own BookWeave is updated only when the owner asks.

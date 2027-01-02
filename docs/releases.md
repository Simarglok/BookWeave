# Releases

Users get tagged versions, not `main`. A release is an issue of its own. Its worker does everything on this page: version, notes, pull request, and after the merge the tag, the publishing and the last checks. Only one release runs at a time.

A release has two [packages](#packages): BookWeave for macOS and for Windows.

*Planned for later:* the Docker image `ghcr.io/simarglok/bookweave` for `linux/amd64` and `linux/arm64`. Until it exists the steps about the image do not apply.

- Betas are `X.Y.Z-beta.N` with tag `vX.Y.Z-beta.N`, a stable release is `X.Y.Z` with tag `vX.Y.Z`. After a stable release the next beta starts a new version. The first line is `0.1.0`.
- Files to change: `Cargo.toml`, then `cargo update --offline -p bookweave`; the notes in English and Russian, `BETA.md` for a beta and `RELEASE.md` for a stable release; `README.md` if features changed.

## Before any release

1. The [checks](../AGENTS.md#checks), and the green Checks workflow of exactly the commit that gets the tag, macOS included: [the check on the owner's Mac](workflow.md#when-github-has-no-mac) does not count here. If GitHub had no machine, run the job again until it is green.
2. Start the [packages](#packages) with an empty data folder: the packaging does that itself. From the second release on also with a copy of data from the previous release (`BOOKWEAVE_DATA`, `--no-icon`), on the Mac at least. Both must work.
3. *Planned:* build a book from the test pages, add a chapter, rebuild. The result is one valid EPUB with all chapters, and one Calibre record.
4. `python3 -B tools/licences.py` on the commit that gets the tag, with the compiler that builds the release. It writes the licence texts of the crates, the C code in them and Rust's standard library to `target/licences.txt`, and stops when a licence does not fit or a text is missing. Without this file there is no package. The packaging runs this step itself and puts the file into both packages.

## Packages

`python3 -B tools/package.py` makes the package for the system it runs on and checks the finished file: the disk image `dist/BookWeave-VERSION-macos-arm64.dmg` on a Mac with Apple silicon, `dist/BookWeave-VERSION-windows-x64.zip` on Windows x64. Beside each lies its `.sha256`. The checks start the program with a data folder of their own, never with the user's.

The workflow `Packages` does both from one commit. It is started by hand and publishes nothing. For the packages of a tag, with `TAG` as the tag:

```sh
gh workflow run packages.yml --ref TAG
gh run list --workflow packages.yml --commit "$(git rev-parse 'TAG^{commit}')"   # gives the ID
gh run watch ID --exit-status
gh run download ID --dir target/scratch/packages                                # an empty folder
(cd target/scratch/packages && mv */BookWeave-* . && rmdir */ && shasum -a 256 -c *.sha256)
```

- After the packaging, `tools/startup_check.py` tries "Start with the computer" with the finished package, through the menu of the icon. It changes what starts with the machine, so it refuses to run anywhere but on GitHub. It cannot restart the machine: that the program really comes up after a restart is an owner check.
- `tools/window_check.py` then uses the window of the finished program as a reader would: it chooses and drops files, saves a book and shows it, follows a link into the browser, closes the window and opens it again, and on Windows starts once without WebView2. It too works only on GitHub. The pictures it takes are the artifacts `pictures-macos` and `pictures-windows`, also when it fails: look at them.
- Both jobs have to be green in one run of exactly the tagged commit. If GitHub had no machine, `gh run rerun ID --failed`. A package built elsewhere is not published.
- The disk image is made with `hdiutil` of macOS alone: BookWeave and a link to the Applications folder, without a background picture or placed icons. `hdiutil` sometimes fails on GitHub's machines with "Resource busy", so the packaging tries to create, attach and detach the image up to four times. Rarely `hdiutil` of macOS 26 writes an image that neither it nor macOS 27 can read, each time anew with the same content. Seen on 2 January 2027 with one content, and with 1 KB more, at the usual level of compression; level 9 was readable, and 42 other sizes were readable at both. So each image is checked at once, and made with another level if need be.
- The bundle ID `io.github.simarglok.bookweave` never changes, and betas and stable releases have the same: they are one application with one data folder.
- Neither package has a publisher: the one for macOS is signed ad hoc, the one for Windows not at all. A paid signature is the owner's decision.
- `bookweave.exe` contains the runtime of Visual C++ (`.cargo/config.toml`). The packaging stops when it asks for a library that is not part of Windows.
- `tools/update_check.py` then builds an older version from the same commit and has it replace itself with the finished package: see [Updating](#updating).
- Around that update `tools/notice_check.py` has both versions show real [notifications](notifications.md): it answers the question of macOS, presses a notification, and sees that the finished version may still show them. Nothing in it asks a site. What the notifications look like is in the same pictures.
- The icons in `icons/` and `icon.png` in the root, which other programs show for the project, are drawn from `web/icon.svg` by `tools/icons.py`, on a Mac, after a change of the picture.

## Updating

BookWeave replaces itself at the press of a button (`src/update/`). What a release has to keep, so that older versions find it:

- The names stay as they are: the tag `vX.Y.Z` or `vX.Y.Z-beta.N`, the files `BookWeave-VERSION-macos-arm64.dmg` and `BookWeave-VERSION-windows-x64.zip`, and beside each its `.sha256` with one line, "sum, two spaces, name". A release without both files for a system is not offered there. A beta is marked as a pre-release on GitHub, a stable release is not.
- In the packages `BookWeave.app` and the folder `BookWeave` with `bookweave.exe` and `licences.txt` stay, as do the bundle ID, the answer to `--version` and, on Windows, the argument `--after-update`. An older version checks the new program with them and starts it.
- The list of releases is asked for at the start and then once a day; after an attempt without a connection, an hour later. Only the program with its icon asks, never one with `--no-icon`, so tests do not.
- Every address is built from the version, and a redirect is followed only to GitHub's own servers. No variable and no setting leads BookWeave anywhere else. For the trial `tools/update_check.py` builds the older version with the feature `update-test`, which asks a server on the same computer; `tools/package.py` stops when a package has that address in it.
- The SHA-256 protects from a damaged or incomplete download. It does not protect from somebody who can change the releases on GitHub: they can change the sum too. Only a signature with a key of our own would.
- The new program is unpacked beside the old one in `.bookweave-update`, checked and tried with `--version`. Then the two change places by renaming, while no work is being saved and no page is on its way from a site; what waits in the queue goes on after the start. If anything fails before that, the old program stays. If the exchange itself breaks off and the old program cannot be put back, its files stay in `.bookweave-update`, and the reader is told to install the new version by hand.

## Beta

Agents publish a beta when it is ready, without asking.

1. Merge the version and the notes into `main` through a pull request.
2. Put an annotated tag on that commit of `main` and push it.
3. Make the [packages](#packages) of the tag. Publish the image as `X.Y.Z-beta.N` and `beta`. Never move `latest` for a beta.
4. Put the lines of both `.sha256` files at the end of a copy of the notes, `target/scratch/notes.md`, then `gh release create vX.Y.Z-beta.N --verify-tag --prerelease --latest=false --notes-file target/scratch/notes.md target/scratch/packages/BookWeave-*`
5. Do the checks after publishing. Tell the owner what is new and what to check by hand.

## Stable

Only after the owner has approved this release. A finished beta or an earlier approval is not enough.

1. Start from the last published beta. Only the version, notes and documentation may differ from it; anything else needs another beta first.
2. Make the tag, in one of two ways:
   - **`main` has nothing else since the beta.** Merge the pull request with the version and the notes, wait for the checks of that commit of `main`, put the annotated tag `vX.Y.Z` on it and push the tag.
   - **`main` has moved on.** Make the branch `release/X.Y.Z` from the beta's tag, the one exception to the branch names, and change the version and the notes there. Do not merge `main` into it. After the review push it and run the checks on the branch itself: `gh workflow run checks.yml --ref release/X.Y.Z`. A pull request would test the mix with `main` instead. When that run is green for exactly the last commit (`gh run list --commit SHA`), put the annotated tag on this commit and push the tag. Only then bring the branch into `main` through a pull request.
3. Make the [packages](#packages) of the tag. Publish the image as `X.Y.Z` and `latest`.
4. Put the lines of both `.sha256` files at the end of a copy of the notes, `target/scratch/notes.md`, then `gh release create vX.Y.Z --verify-tag --latest --notes-file target/scratch/notes.md target/scratch/packages/BookWeave-*`
5. Do the checks after publishing. Only then delete the GitHub pre-releases of this version: `gh release delete TAG --yes`, without `--cleanup-tag`. Their tags stay.

## After publishing

- Download the published files into an empty scratch folder with `gh release download TAG`, compare them with `shasum -a 256 -c *.sha256`, copy the application out of the one for the Mac, start `BookWeave.app/Contents/MacOS/BookWeave --no-icon` with `BOOKWEAVE_DATA` set to an empty folder and compare the version. In the scratch folder, so that nothing appears in the Finder:

  ```sh
  mkdir volume && hdiutil attach BookWeave-*.dmg -readonly -nobrowse -mountpoint volume
  ditto volume/BookWeave.app BookWeave.app; hdiutil detach volume
  ```

  The one for Windows can only be compared here.
- Pull the image by its tag into an empty scratch folder, start it and compare the version.
- `gh release view` without a tag shows the last stable release.
- Publishing is not installing: the owner's own BookWeave is updated only when the owner asks.

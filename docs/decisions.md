# Decisions

What the owner has decided, newest last. A decision is changed only by the owner. When something here is replaced, say so in the old row and add a new one.

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-27 | BookWeave is written in Rust | BookSplice already has an EPUB writer and checker and a reader of AO3 downloads in Rust. The alternative was Python with FanFicFare: a faster start, but no shared code |
| 2026-12-27 | Updates are downloaded by a button | Until there is a wish for automatic downloads per subscription |
| 2026-12-27 | A new text under the same chapter ID is a correction, a new ID is a new chapter | |
| 2026-12-27 | Text the author has deleted is kept, and the user is told | Saved text is never lost |
| 2026-12-27 | File names and anchors of unchanged chapters stay the same after a rebuild | So that readers can keep position and notes. Has to be tested with Readest and KOReader before it is promised |
| 2026-12-27 | An update replaces only the EPUB file in Calibre, no fields | Fields may have been edited by hand |
| 2026-12-27 | Agents merge into `main` after an independent review and green checks | There are no users of `main`: they get tagged versions |
| 2026-12-27 | Agents publish betas when they are ready. A stable release needs the owner's approval each time | |
| 2026-12-27 | The way of working comes from arcanum-steamwoven, without its merge queue, groups of pull requests, requirements matrix and nightly backlog walk | They solve problems of hundreds of parallel tasks |
| 2026-12-27 | Books from AO3 come in two ways: BookWeave loads them itself, at a careful pace, and the user can hand over a downloaded file | An update by the first way can take hours; that is accepted. Details: [AO3](sites/ao3.md#pace) |
| 2026-12-27 | BookWeave is a free application with a local server on the user's own computer. The user is responsible for how it is used. At this stage the project offers no public service or hosting | |
| 2026-12-27 | Works for adults on AO3: the user chooses what to load, within what AO3 offers them. BookWeave adds no rules of its own | BookWeave is an interface for loading. Who gets which works is a matter of AO3's policies |
| 2026-12-27 | Works for registered users on AO3: signing in from the application is to be worked out, first as a study in [issue 9](https://github.com/Simarglok/BookWeave/issues/9) | AO3 requires it for these works |
| 2026-12-27 | BookWeave is an ordinary application for macOS and Windows, in Rust. A Docker image stays in the plans | The image is not needed now |
| 2026-12-27 | Signing in to AO3 waits until after the first version. Then a small trial program comes first, run by the owner with their own account; signing in is built if the trial works. Until then works for registered users come as files. This settles the row above about signing in | [Study](sites/ao3.md#signing-in): only a trial can show whether AO3 accepts it |
| 2026-12-28 | Code from BookSplice may be used in BookWeave under MIT. The owner intends to put BookSplice under MIT later | BookWeave is under MIT, and BookSplice has no licence file yet |
| 2026-12-28 | The author's end notes on a work stand on a page of their own after the last chapter, listed in the contents. The first page does not hint at them. Works saved before keep theirs among the first notes until their next file | They often tell how the story ends. The line between old notes may be the author's own, so they cannot be split safely |
| 2026-12-29 | A browser extension for AO3 is in the plans, after the first version: one press hands the one open page over to BookWeave ([issue 42](https://github.com/Simarglok/BookWeave/issues/42)) | It also brings in works that only registered users can see, without BookWeave knowing a password |
| 2026-12-29 | When GitHub has twice given no macOS machine for a commit, a check of that commit on the owner's Mac stands in for the macOS check of a merge, not of a release. Details: [workflow](workflow.md#when-github-has-no-mac) | On 28 and 29 December most first attempts found no machine, and merges waited for hours. Releases go to users, so they keep the check on GitHub |
| 2026-12-30 | BookWeave is an icon in the menu bar of macOS or beside the clock on Windows, and its page opens in the user's own browser. No window of its own for now; one may come later. Replaced on 2027-01-01 | BookWeave has to run for a long time, and the page in the browser is ready |
| 2027-01-01 | The download for the Mac is a disk image: open it, drag BookWeave onto the Applications folder. The one for Windows stays a ZIP file | The way users of a Mac know |
| 2027-01-01 | BookWeave has a window of its own, in place of the browser. It shows the page in the web view of the system; the icon stays, and closing the window does not stop the program. This replaces the row of 2026-12-30 | For readers who are not at home with computers a tab is not a program |
| 2027-01-01 | The user can remove a loaded work from the list. After a confirmation that says so, its saved chapters are deleted too, also those no longer on the site; EPUB files that were already downloaded stay. The one exception to "saved text is never lost" | For example after adding a wrong link |
| 2027-01-01 | BookWeave updates itself as BookSplice does: it looks for new releases on GitHub, shows a button, and replaces itself after a press. The download is compared with the published SHA-256; there is no signing key of our own. In the owner's words: «автообновление аналогично BookSplice». Unlike there, users of a beta are offered stable releases too | For readers who are not at home with computers, downloading and replacing a program is the hard part |
| 2027-01-01 | BookWeave is for people who read a lot and are not at home with computers. Every screen and text is measured by someone who does not know what an EPUB or a server is | Twice a proposal was measured by the owner's own setup or by a technical user, and had to be changed |
| 2027-01-01 | Every book has a cover in the look "Threads": a dark ground, the title large, the author below, interwoven threads in the lower part. Chosen from three pictures, in the owner's words: «да, бери «Нити»» | |

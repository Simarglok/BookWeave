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

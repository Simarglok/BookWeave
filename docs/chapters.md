# Which chapter is which

How `src/chapters.rs` recognises saved chapters in a newly read work. It knows no site and no storage.

**With IDs of the site** nothing has to be recognised: the same ID is the same chapter, a new ID is a new one ([decision](decisions.md)).

**Without them**, as in a [downloaded AO3 file](sites/ao3.md#downloaded-files), or when a page of the site follows a file, these signs count, the surest first. A sign counts only when it fits exactly one saved and one new chapter.

1. The same text and the same title.
2. The same text of at least 40 words.
3. The same text and title directly after a known chapter, or at the beginning. This is enough for a short text too.
4. The same title, and at least a tenth of the text.
5. At least half of the shorter text, in runs of four words, and both texts have at least 40 words.
6. The same title between the same two known chapters, with any text.

What is left:

| Result | When |
| --- | --- |
| New | No saved chapter without a partner fits by text or title, and none stands in the same place that could be it |
| Missing | The same, seen from the saved chapter |
| Unclear, with the saved chapters it may be | Everything else. Examples: a chapter without a title was rewritten completely; a chapter was cut in two; "Coming soon" now stands one chapter later |

A chapter with another title **and** another text in the same place is new, and the old one is missing. If the author did replace it, nothing is lost: the old text stays.

- **The number in front is no title.** "Chapter 3" and "Chapter 3: Storm" have the names "" and "Storm". An inserted chapter changes the numbers after it, and that is not "renamed".
- **Corrected** means other words or pictures in the text, the summary or the notes. A change of the look alone, such as italics, is not reported. The newly read HTML and title are always the ones to take.
- **IDs.** A known chapter keeps its `own_id`, also when its `site_id` becomes known, and a file does not take the `site_id` away. A new chapter without a `site_id` gets an `own_id` from the caller. An unclear one gets nothing until somebody has decided.
- Moved chapters are recognised. The new order is the order of the newly read list.

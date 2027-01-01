# Which chapter is which

How `src/chapters.rs` recognises saved chapters in a newly read work. It knows no site and no storage.

**With IDs of the site** nothing has to be recognised: the same ID is the same chapter, a new ID is a new one ([decision](decisions.md)).

**Without them**, as in a [downloaded AO3 file](sites/ao3.md#downloaded-files), or when a page of the site follows a file, these signs count, the surest first. A sign counts only when it fits exactly one saved and one new chapter.

1. The same text and the same title.
2. The same text of at least 40 words.
3. The same text and title directly after a known chapter, or at the beginning. This is enough for a short text too.
4. At least half of both texts, or four fifths when both have a title and not the same one.
5. The same title, at least a tenth of the shorter text, and no other chapter in question in the same place.
6. At least half of the shorter text in the same place, unless both have a title and not the same one: the chapter has grown, or lost a part.

For 4 to 6 the texts are compared in runs of four words. Runs that stand in several chapters of the work, such as a greeting, do not count, and both texts need at least 40 others. "The same place" is between the same two known chapters.

What is left:

| Result | When |
| --- | --- |
| New | No saved chapter without a partner fits by text or title, and none stands in the same place that could be it |
| Missing | The same, seen from the saved chapter |
| Unclear, with the saved chapters it may be | Everything else. Examples: a chapter was rewritten completely under its old title or without one; a chapter was cut into two halves; a short note was reworded; "Coming soon" now stands one chapter later |

A chapter with another title **and** another text in the same place is new, and the old one is missing. If the author did replace it, nothing is lost: the old text stays.

- **The number in front is no title.** "Chapter 3" and "Chapter 3: Storm" have the names "" and "Storm". An inserted chapter changes the numbers after it, and that is not "renamed". `Library::save` uses the same function: when nothing but this number has changed, the chapter is not "corrected" and no earlier copy is kept, but the new title is saved. Any other form, such as "3", "1984" or "Chapter Three", counts as a real title.
- **Corrected** means other words or pictures in the text, the summary or the notes. A change of the look alone, such as italics, is not reported. A picture that was only [loaded](pictures.md) since then is no correction. The newly read HTML and title are always the ones to take.
- **IDs.** A known chapter keeps its `own_id`, also when its `site_id` becomes known, and a file does not take the `site_id` away. A new chapter without a `site_id` gets an `own_id` from the caller. An unclear one gets nothing until somebody has decided.
- **A file of a work planned with one chapter has no notes of the chapter.** When the saved chapter has some, for example from a page of the site, the result says "corrected" and the new notes are empty. Do not take them for deleted.
- **Who asks.** For a file the answer of the API holds the question, and the file is sent again. A work [loaded from its site](following.md) waits in the database until the user has answered. In both cases nothing is saved before.
- **Cut or joined in unequal parts:** the larger part goes on as the old chapter, and the smaller one is new or missing. After joining, the text of the missing chapter also stands in the other one.
- Moved chapters are recognised. The new order is the order of the newly read list.

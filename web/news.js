// What the page has to do with the notifications about new chapters. Showing them
// is the business of the program (src/tray/notice.rs).

/** Notifications speak the language of the page, and only the page knows it. */
export function tellLanguage(call, lang) {
  // Without an answer they stay as they were.
  call("/api/settings", [["language", lang]], { method: "POST" }).catch(() => {});
}

/** The reader has pressed a notification: its address ends with "#new=" and the
 * works, and the first of them in the list comes in sight. `load` brings the
 * list up to date and resolves when it is there. */
export function leadToNews(load) {
  const lead = async () => {
    if (!location.hash.startsWith("#new=")) return;
    const wanted = location.hash.slice(5).split(",").map(decodeURIComponent);
    // The same notification may lead here again.
    history.replaceState(null, "", location.pathname);
    await load();
    const rows = [...document.querySelectorAll("#books .row")];
    const has = (row) => wanted.some((key) => row.querySelector(`[data-focus^="${CSS.escape(key)} "]`));
    const row = rows.find(has);
    if (!row) return;
    row.tabIndex = -1;
    row.focus({ preventScroll: true });
    row.scrollIntoView({ block: "center" });
  };
  addEventListener("hashchange", lead);
  lead();
}

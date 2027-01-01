// A newer BookWeave: the button above the page, and a dialog while the program
// replaces itself. What happens is known to the server alone; this only shows it.
// The dialog covers the page on purpose: nothing new should be begun that the
// restart would cut off.

import { el } from "./questions.js";

const bar = document.getElementById("update");
const dialog = document.getElementById("updating");
const ENDS = ["preparing", "waiting", "restarting"];

let page; // { texts, call, busy, tell }
let now = { state: "none" };
let drawn = "";
let timer;

/** Whether the dialog is open. */
export const updating = () => dialog.open;

const doing = () => ["loading", ...ENDS].includes(now.state);

async function ask(method = "GET") {
  clearTimeout(timer);
  const before = now.state;
  try {
    now = await (await page.call("/api/update", [], { method })).json();
  } catch (error) {
    if ([...ENDS, "gone"].includes(before)) {
      // Most likely it starts again. In a browser this page stays behind then, and
      // the new program opens another one. If it does answer, it goes on here.
      now = { ...now, state: "gone" };
    } else if (method !== "GET") {
      page.tell(error.message, { warn: true });
    }
  }
  showUpdate();
  if (document.hidden && !doing()) return;
  timer = setTimeout(ask, doing() ? 700 : now.state === "gone" ? 3_000 : now.state === "asking" ? 2_000 : 600_000);
}

function press() {
  // A file on its way or an open question would be lost.
  if (page.busy()) page.tell(page.texts().updateBusy, { warn: true });
  else ask("POST");
}

/** Draws what is known, in the language of the page. */
export function showUpdate() {
  const t = page.texts();
  const { state, label, message } = now;
  const look = JSON.stringify([t.language, state, label, message]);
  if (look !== drawn) {
    drawn = look;
    drawBar(t);
    if (state === "failed") drawFailure(t);
    else if (doing() || state === "gone") drawProgress(t);
    else if (dialog.open) dialog.close();
  }
  const progress = dialog.querySelector("progress");
  if (progress && state === "loading") {
    progress.value = now.percent;
    dialog.querySelector(".percent").textContent = `${now.percent} %`;
  }
}

function drawBar(t) {
  bar.hidden = !now.label;
  if (!now.label) return bar.replaceChildren();
  const note = el("span", { className: "visually-hidden" }, ` (${t.newTab})`);
  bar.replaceChildren(
    el("p", {}, t.updateOut),
    el("a", { className: "quiet", href: now.page, target: "_blank", rel: "noopener noreferrer" }, t.updateNews, note),
    el("button", { type: "button", className: "primary", id: "update-start", onclick: press }, t.updateTo(now.label)),
  );
}

function open(title, content, buttons) {
  const heading = el("h1", { id: "updating-title", tabIndex: -1 }, title);
  dialog.replaceChildren(heading, ...content, buttons.length ? el("div", { className: "actions" }, ...buttons) : "");
  if (!dialog.open) dialog.showModal();
  heading.focus();
}

function drawProgress(t) {
  const { state } = now;
  const what = t.updateSteps[state];
  // Only the words change: a screen reader reads them, and the focus stays.
  const words = dialog.querySelector(".step");
  const loading = state === "loading";
  if (!words || !dialog.open || !dialog.querySelector("progress")) {
    const cancel = el("button", { type: "button", className: "stop", onclick: () => ask("DELETE") }, t.cancel);
    open(
      t.updateTitle(now.label),
      [
        el("p", { className: "step", role: "status" }, what),
        el("progress", { max: 100, "aria-label": t.updateSteps.loading }),
        el("p", { className: "muted percent" }),
        el("p", { className: "muted" }, t.updateKeeps),
      ],
      [cancel],
    );
  } else {
    words.textContent = what;
  }
  if (!loading) {
    dialog.querySelector("progress").removeAttribute("value");
    dialog.querySelector(".percent").textContent = "";
  }
  if (state === "restarting" || state === "gone") {
    dialog.querySelector(".actions")?.remove();
    if (state === "gone") dialog.querySelector("progress").remove();
  }
}

function drawFailure(t) {
  const close = el("button", { type: "button", onclick: () => ask("DELETE") }, t.close);
  const again = () => el("button", { type: "button", className: "primary", onclick: press }, t.tryAgain);
  const note = () => el("span", { className: "visually-hidden" }, ` (${t.newTab})`);
  const get = () =>
    el("a", { className: "button primary", href: now.page, target: "_blank", rel: "noopener noreferrer" }, t.updatePage, note());
  const what = el("p", { id: "updating-about", role: "alert" }, now.message);
  open(t.updateFailed, [what, now.lost ? "" : el("p", { className: "muted" }, t.updateOld)], [close, now.by_hand ? get() : again()]);
}

// Esc does what the button beside the words does. Without one it does nothing.
dialog.addEventListener("cancel", (event) => {
  event.preventDefault();
  if (now.state !== "restarting" && now.state !== "gone") ask("DELETE");
});
dialog.addEventListener("close", () => {
  dialog.replaceChildren();
  document.getElementById("update-start")?.focus();
});
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) ask();
});

/** `texts` gives those of the language, `busy` whether the page is in the
 * middle of something. */
export function watchUpdates(set) {
  page = set;
  ask();
}

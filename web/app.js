// The list of works: add a file, see what is new, download the book.

import { TEXTS } from "./texts.js";
import { askChapters, askOlder, el } from "./questions.js";

const byId = (id) => document.getElementById(id);
const KINDS = ["added", "corrected", "removed", "returned"];

let lang, t;
let works = null; // null until the first answer
let trouble = ""; // why there is no list
const open = new Set(); // rows that are open
const running = new Map(); // row → what is being done with it
let shown = "";

const key = (work) => `${work.site}/${work.id}`;

// Language

function chooseLanguage() {
  const chosen = localStorage.getItem("language") ?? "";
  const system = navigator.languages.map((l) => l.slice(0, 2).toLowerCase());
  lang = chosen in TEXTS ? chosen : (system.find((l) => l in TEXTS) ?? "en");
  t = TEXTS[lang];
  document.documentElement.lang = lang;
  for (const place of document.querySelectorAll("[data-text]")) {
    place.textContent = t[place.dataset.text];
  }
  byId("language").value = chosen in TEXTS ? chosen : "";
  byId("language").setAttribute("aria-label", t.language);
}

/** A site's date for the user; one that does not exist as it is. */
function day(date) {
  const time = new Date(date);
  if (isNaN(time)) return date;
  return new Intl.DateTimeFormat(lang, { dateStyle: "long", timeZone: "UTC" }).format(time);
}

// The server

const offline = () => Object.assign(new Error(t.offline), { code: "offline" });

/** The answer, or an error with a message for the user. `code` and `more`
 * are what the server said. */
async function call(path, parameters = [], options = {}) {
  const query = new URLSearchParams([["lang", lang], ...parameters]);
  let answer;
  try {
    answer = await fetch(`${path}?${query}`, options);
    if (answer.ok) return answer;
  } catch {
    throw offline();
  }
  const more = await answer.json().catch(() => ({}));
  const error = new Error(more.error?.message ?? t.offline);
  throw Object.assign(error, { code: more.error?.code, more });
}

/** Everything that was sent has to arrive. */
async function whole(reading) {
  try {
    return await reading;
  } catch {
    throw offline();
  }
}

async function load() {
  try {
    ({ works } = await whole((await call("/api/works")).json()));
    trouble = "";
  } catch (error) {
    works = null;
    trouble = error.message;
  }
  show();
}

// Messages

/** Before something new. What is still going on keeps its messages, and so
 * do the files that were refused meanwhile. */
function clear() {
  if (!batches && !running.size) byId("notices").replaceChildren();
}

function tell(text, { warn = false, more = [] } = {}) {
  const close = el("button", { type: "button" }, t.close);
  const notice = el("div", { className: warn ? "notice warn" : "notice" }, el("div", {}, text, ...more), close);
  close.onclick = () => {
    notice.remove();
    byId("add").focus();
  };
  byId("notices").append(notice);
  return notice;
}

// Adding files, one after another

let queue = Promise.resolve();
let batches = 0; // not finished yet

function add(files) {
  if (!files.length) return;
  clear();
  batches += 1;
  queue = queue.then(async () => {
    for (const file of files) await addOne(file);
    batches -= 1;
  });
}

async function addOne(file) {
  const waiting = tell(t.reading(file.name));
  byId("add").setAttribute("aria-disabled", "true");
  try {
    let data;
    try {
      // Now, so that a question later is about the same content.
      data = await file.arrayBuffer();
    } catch {
      throw new Error(t.unreadableFile);
    }
    const answer = await send(data);
    if (answer) report(answer);
    else tell(t.left(file.name));
  } catch (error) {
    // Without an answer the file may have been saved all the same.
    const text = error.code === "offline" ? t.unsure : t.refused;
    tell(text(file.name, error.message), { warn: true });
  } finally {
    waiting.remove();
    byId("add").removeAttribute("aria-disabled");
  }
  await load();
}

/** Sends the file until the server has no more questions. Null: not added. */
async function send(data) {
  const answers = [];
  for (;;) {
    try {
      const sent = await call("/api/files", answers, { method: "POST", body: data });
      return await whole(sent.json());
    } catch (error) {
      if (error.code === "older_file") {
        if (!(await askOlder(t, day, error.more))) return null;
        answers.push(["older", "yes"]);
      } else if (error.code === "unclear_chapters") {
        const chosen = await askChapters(t, error.more);
        if (!chosen) return null;
        answers.push(...chosen.map((c) => ["chapter", c]));
      } else throw error;
    }
  }
}

const counts = (lists) => KINDS.filter((k) => lists[k].length).map((k) => t[k](lists[k].length));

function report(answer) {
  const { work, damaged } = answer;
  const what = counts(answer).join(", ");
  if (answer.new_work) tell(t.addedWork(work.title, t.chapters(work.chapters)));
  else tell(what ? t.updatedWork(work.title, what) : t.nothingNew(work.title));
  if (!["ready", "waiting"].includes(work.book.state) && work.book.message) {
    tell(work.book.message, { warn: true });
  }
  if (damaged) {
    const places = damaged.chapters.map(chapterLine);
    if (damaged.details) places.unshift(el("li", {}, t.details));
    tell(damaged.message, { warn: true, more: [el("ul", {}, ...places)] });
  }
}

// Books

/** One thing at a time with a row. */
async function withRow(work, doing, task) {
  if (running.has(key(work))) return;
  clear();
  running.set(key(work), doing);
  show();
  try {
    await task();
  } catch (error) {
    tell(error.message, { warn: true });
  }
  running.delete(key(work));
  await load();
}

const address = (work) => `/api/works/${encodeURIComponent(work.site)}/${encodeURIComponent(work.id)}`;

const download = (work) =>
  withRow(work, "download", async () => {
    const answer = await call(`${address(work)}/book`);
    const epub = await whole(answer.blob());
    const name = /filename\*=UTF-8''(\S+)/.exec(answer.headers.get("content-disposition"));
    const url = URL.createObjectURL(epub);
    el("a", { href: url, download: name ? decodeURIComponent(name[1]) : `${work.id}.epub` }).click();
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
    tell(t.downloaded(work.title));
    // Only now, with the whole book here, is nothing in it new any more.
    const state = answer.headers.get("bookweave-state");
    if (state) await call(`${address(work)}/downloaded`, [["state", state]], { method: "POST" });
  });

const build = (work) =>
  withRow(work, "build", async () => {
    await call(`${address(work)}/book`, [], { method: "POST" });
    tell(t.built(work.title));
  });

// The list

const chapterLine = (c) => el("li", { dir: "auto" }, c.title || t.chapter(c.number));

function news(work) {
  const lists = work.news;
  // Every chapter is new: the book was never downloaded.
  const fresh = lists.added.length === work.chapters;
  const tags = fresh ? [t.newBook, ...counts({ ...lists, added: [] })] : counts(lists);
  if (!tags.length) {
    // Beside "The book is not up to date" this would only confuse.
    return t.states[work.book.state] ? null : el("p", { className: "muted quiet" }, t.noNews);
  }
  const details = el(
    "details",
    { open: open.has(key(work)) },
    el(
      "summary",
      { "data-focus": `${key(work)} news` },
      el("span", { className: "tags" }, ...tags.map((text) => el("span", { className: "tag" }, text))),
    ),
    el(
      "div",
      { className: "changes" },
      ...KINDS.filter((k) => lists[k].length).flatMap((k) => [
        el("h3", {}, t.lists[k]),
        el("ul", {}, ...lists[k].map(chapterLine)),
        k === "removed" ? el("p", { className: "muted" }, t.kept) : null,
      ]),
    ),
  );
  details.addEventListener("toggle", () => {
    if (details.open) open.add(key(work));
    else open.delete(key(work));
  });
  return details;
}

function row(work) {
  const { state, message } = work.book;
  const doing = running.get(key(work));
  const button = (action, text, primary) => {
    const label = doing === action ? { download: t.downloading, build: t.building }[action] : text;
    return el(
      "button",
      {
        type: "button",
        className: primary ? "primary" : "",
        "aria-label": t.of(label, work.title),
        "aria-disabled": String(Boolean(doing)),
        "data-focus": `${key(work)} ${action}`,
        onclick: () => (action === "build" ? build(work) : download(work)),
      },
      label,
    );
  };
  const buttons = {
    ready: () => [button("download", t.download, true)],
    waiting: () => [button("download", t.download, true)],
    outdated: () => [button("build", t.build, true), button("download", t.downloadOld)],
    missing: () => [button("build", t.build, true)],
    unreadable: () => [button("build", t.build, true)],
  };
  const says = t.states[state];
  const about = [
    work.authors.join(", ") || t.noAuthor,
    t.chapters(work.chapters) + (work.removed_chapters ? ` (${t.gone(work.removed_chapters)})` : ""),
    t.status[work.status],
  ];
  return el(
    "li",
    { className: "row" },
    el(
      "div",
      {},
      el("h2", { dir: "auto" }, work.title),
      el("p", { className: "muted" }, el("bdi", {}, about[0]), ` · ${about.slice(1).filter(Boolean).join(" · ")}`),
      news(work),
      says &&
        el(
          "div",
          { className: "trouble" },
          el("span", { className: "tag warn" }, says[0]),
          el("p", { className: "muted" }, says[1]),
          // For the others the words above say it all.
          state === "unreadable" ? el("p", { className: "muted" }, message) : null,
        ),
    ),
    el("div", { className: "actions" }, ...buttons[state]()),
  );
}

function content() {
  if (trouble) {
    const retry = el("button", { type: "button", onclick: load, "data-focus": "retry" }, t.retry);
    return el("div", { className: "card empty", role: "alert" }, el("p", {}, trouble), retry);
  }
  if (works.length) return el("ul", { className: "card", role: "list" }, ...works.map(row));
  return el(
    "div",
    { className: "card empty" },
    el("h2", {}, t.emptyTitle),
    el("p", {}, t.emptyIntro),
    el("ol", {}, ...t.emptySteps.map((step) => el("li", {}, step))),
    el("p", {}, t.emptyLater),
  );
}

function show() {
  if (!works && !trouble) return;
  const now = JSON.stringify([lang, works, trouble, [...running]]);
  if (now === shown) return;
  shown = now;
  const books = byId("books");
  const focused = books.contains(document.activeElement) ? document.activeElement.dataset.focus : null;
  books.replaceChildren(content());
  if (focused) {
    const all = [...books.querySelectorAll("[data-focus]")];
    const [row] = focused.split(" ");
    const same = all.find((e) => e.dataset.focus === focused);
    // The button may have become another one, such as "Download" after "Build".
    const near = all.findLast((e) => e.dataset.focus.startsWith(`${row} `));
    (same ?? near ?? byId("add")).focus();
  }
}

// What the user does

byId("add").onclick = () => {
  if (byId("add").getAttribute("aria-disabled") !== "true") byId("file").click();
};
byId("file").onchange = () => {
  add([...byId("file").files]);
  byId("file").value = ""; // the same file may be chosen again
};
const hasFiles = (event) => event.dataTransfer?.types.includes("Files");
const mark = (on) => document.documentElement.classList.toggle("dragging", on);
addEventListener("dragover", (event) => {
  if (!hasFiles(event)) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = "copy";
  mark(true);
});
addEventListener("dragleave", (event) => {
  if (!event.relatedTarget) mark(false);
});
addEventListener("drop", (event) => {
  if (!hasFiles(event)) return;
  event.preventDefault();
  mark(false);
  add([...event.dataTransfer.files]);
});
byId("language").onchange = () => {
  localStorage.setItem("language", byId("language").value);
  chooseLanguage();
  clear();
  load();
};
// A book may have become free, or another window has changed the list.
document.addEventListener("visibilitychange", () => {
  if (!document.hidden && !running.size) load();
});

chooseLanguage();
load();

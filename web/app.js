// The list of works: add a link or a file, see what is new, update and download
// the book. What is asked of a site only gives an order there (docs/following.md);
// the list then tells what has become of it.

import { showHelp } from "./help.js";
import { leadToNews, tellLanguage } from "./news.js";
import { TEXTS } from "./texts.js";
import { showUpdate, updating, watchUpdates } from "./update.js";
import { askAdult, askChapters, askCover, askOlder, askRemove, askSettings, el } from "./questions.js";

const byId = (id) => document.getElementById(id);
const KINDS = ["added", "corrected", "removed", "returned"];

let lang, t;
// Null until the first answer: { works, links, site, loads_adult }.
let list = null;
let trouble = ""; // why there is no list
const open = new Set(); // rows that are open
const running = new Map(); // row → what is being done with it
let shown = "";

const key = (work) => `${work.site}/${work.id}`;

// Language

const chosenLanguage = () => {
  const chosen = localStorage.getItem("language");
  return chosen in TEXTS ? chosen : "";
};

function chooseLanguage() {
  const chosen = chosenLanguage();
  const system = navigator.languages.map((l) => l.slice(0, 2).toLowerCase());
  lang = chosen in TEXTS ? chosen : (system.find((l) => l in TEXTS) ?? "en");
  t = TEXTS[lang];
  document.documentElement.lang = lang;
  for (const place of document.querySelectorAll("[data-text]")) {
    place.textContent = t[place.dataset.text];
  }
  byId("link").placeholder = t.link;
  byId("update").setAttribute("aria-label", t.updateLabel);
  showHelp(lang);
}

/** A site's date for the user; one that does not exist as it is. */
function day(date) {
  const time = new Date(date);
  if (isNaN(time)) return date;
  return new Intl.DateTimeFormat(lang, { dateStyle: "long", timeZone: "UTC" }).format(time);
}

/** Days from today, by the calendar here. */
function daysTo(time) {
  const midnight = (date) => new Date(date).setHours(0, 0, 0, 0);
  return Math.round((midnight(time) - midnight(Date.now())) / 86_400_000);
}

/** "tomorrow at 9:40 PM", "2 January at ...". */
function moment(iso) {
  const time = new Date(iso);
  const clock = new Intl.DateTimeFormat(lang, { timeStyle: "short" }).format(time);
  const near = t.at[daysTo(time)];
  if (near) return `${near} ${clock}`;
  const date = new Intl.DateTimeFormat(lang, { day: "numeric", month: "long" }).format(time);
  return `${date} ${t.at.other} ${clock}`;
}

// The server

// Only without the icon has BookWeave shown an address (src/server/page.rs).
/** BookWeave runs in a terminal and has shown its address there. */
const inTerminal = "address" in document.documentElement.dataset;
const unreachable = () => (inTerminal ? t.offlineAddress : t.offline);
const offline = () => Object.assign(new Error(unreachable()), { code: "offline" });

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
  const error = new Error(more.error?.message ?? unreachable());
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

let asked = 0;
let newest;

/** Done when the list shows what the newest call has found, also for an earlier one. */
function load() {
  newest = loadNow();
  return newest;
}

async function loadNow() {
  asked += 1;
  const mine = asked;
  let answer = null;
  let why = "";
  try {
    answer = await whole((await call("/api/works")).json());
  } catch (error) {
    why = error.message;
  }
  // A later call knows more.
  if (mine !== asked) return newest;
  if (answer && list) announce(list, answer);
  list = answer;
  trouble = why;
  show();
  lookAgain();
  offerCovers();
}

let timer;

/** Orders are carried out without this page, so it looks from time to time:
 * often only while something may arrive soon, and never when nobody sees it. */
function lookAgain() {
  clearTimeout(timer);
  if (document.hidden) return;
  const all = list ? [...list.works, ...list.links].map((work) => work.follow) : [];
  let wait = 60_000;
  // A picture for the cover comes in seconds, and the question waits for a quiet moment.
  const covers = Boolean(list?.works.some(({ cover }) => cover.loading || cover.offer === "ask"));
  // Then the book is built anew with the pictures of its text.
  const pictures = Boolean(list?.works.some((work) => work.pictures.loading));
  if (list && !covers && !pictures && !all.some((f) => f.followed || f.wanted)) return;
  if (pictures) wait = 10_000;
  if (covers) wait = 5_000;
  if (list?.site.state === "free" && all.some((f) => f.wanted && !f.next)) wait = 5_000;
  if (list?.site.until && !covers && !pictures) {
    const rest = new Date(list.site.until) - Date.now() + 2_000;
    wait = Math.max(5_000, Math.min(wait, rest));
  }
  timer = setTimeout(() => (running.size ? lookAgain() : load()), wait);
}

const withdrawn = new Set(); // rows whose order the user has just taken back

/** Tells screen readers which orders are done. Everybody else sees the row. */
function announce(before, now) {
  const wanted = new Map([...before.works, ...before.links].map((w) => [key(w), w.follow.wanted]));
  const done = [...now.works, ...now.links].filter(
    (w) => wanted.get(key(w)) && !w.follow.wanted && !withdrawn.has(key(w)),
  );
  withdrawn.clear();
  if (done.length) say(done.map((w) => `${name(w)}: ${outcome(w, wanted.get(key(w)))}.`).join(" "));
}

function outcome(work, wanted) {
  const { question, problem } = work.follow;
  if (question) return t.needsAnswer;
  if (problem) return problem.message.replace(/\.$/, "");
  if (wanted === "check") return found(work).join(", ") || t.nothingOnSite;
  return counts(work.news).join(", ") || t.noNews;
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

// Adding a link

/** An empty text takes the error away. */
function linkError(text) {
  byId("link-error").textContent = text;
  if (text) byId("link").setAttribute("aria-invalid", "true");
  else byId("link").removeAttribute("aria-invalid");
}

let sending = false;

async function addLink() {
  if (sending) return;
  sending = true;
  linkError("");
  clear();
  try {
    const sent = await call("/api/links", [], { method: "POST", body: byId("link").value });
    const answer = await whole(sent.json());
    byId("link").value = "";
    tell(answer.known ? t.linkKnown : answer.saved ? t.linkFollowed : t.linkNew);
  } catch (error) {
    linkError(error.message);
    byId("link").focus();
  }
  sending = false;
  await load();
}

/** The messages are beside the list. */
function leaveHelp() {
  if (!byId("help").hidden) location.hash = "";
}

// Adding files, one after another

let queue = Promise.resolve();
let batches = 0; // not finished yet

function add(files) {
  if (!files.length || updating()) return;
  leaveHelp();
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
  const focused = document.activeElement?.dataset.focus;
  clear();
  failed.delete(key(work));
  running.set(key(work), doing);
  show();
  try {
    await task();
  } catch (error) {
    tell(error.message, { warn: true });
  }
  running.delete(key(work));
  await load();
  // A question returns the focus to a button that is not there any more.
  if (focused && document.activeElement === document.body) focusOn(focused);
}

const address = (work) => `/api/works/${encodeURIComponent(work.site)}/${encodeURIComponent(work.id)}`;

// What a reader sees at the buttons of a row about the file they get.
const failed = new Map(); // row → why there is no file
const handed = new Map(); // row → which saved state of the book this page has given to the browser
let fresh = ""; // the row whose file has just arrived: its words come with a movement

/** For screen readers; everybody else sees the row. */
const say = (text) => (byId("said").textContent = text);

/** Without the program's own window: BookWeave does not learn where the file is. */
async function throughBrowser(work) {
  const answer = await call(`${address(work)}/book`);
  const epub = await whole(answer.blob());
  const name = /filename\*=UTF-8''(\S+)/.exec(answer.headers.get("content-disposition"));
  const url = URL.createObjectURL(epub);
  el("a", { href: url, download: name ? decodeURIComponent(name[1]) : `${work.id}.epub` }).click();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
  const state = answer.headers.get("bookweave-state");
  handed.set(key(work), Math.floor(Number(state) / 1000));
  // Only now, with the whole book here, is nothing in it new any more.
  if (!state) return;
  try {
    await call(`${address(work)}/downloaded`, [["state", state]], { method: "POST" });
  } catch {
    // The reader has the book all the same. What is new is only shown longer.
  }
}

/** In the window of BookWeave the program itself saves the book: a web view
 * cannot. It answers when the whole file is there. */
async function download(work) {
  const row = key(work);
  if (running.has(row)) return;
  await withRow(work, "download", async () => {
    say(t.downloading);
    // Mostly it takes no time at all, and nobody would see that it was done.
    const seen = new Promise((done) => setTimeout(done, 700));
    try {
      if (window.bookweaveWindow) await call(`${address(work)}/save`, [], { method: "POST" });
      else await throughBrowser(work);
      fresh = row;
    } catch (error) {
      failed.set(row, error.message);
    }
    await seen;
  });
  sayFile(work);
}

/** Opens the folder with the file marked. */
async function showFile(work) {
  failed.delete(key(work));
  try {
    await call(`${address(work)}/show`, [], { method: "POST" });
  } catch (error) {
    // That it is gone is told by the list.
    if (error.code !== "no_file") failed.set(key(work), error.message);
    await load();
    return sayFile(work);
  }
  show();
}

function sayFile(work) {
  const now = list?.works.find((w) => key(w) === key(work));
  const why = failed.get(key(work));
  // The row has gone meanwhile, and its words with it.
  if (list && !now && why) tell(why, { warn: true });
  else say((now && fileOf(now)?.text) ?? "");
}

/** Whether there is something that a file saved before lacks. */
const changed = (work) => lacksMore(work) || work.pictures.changed;
/** Something else than pictures of the text. */
const lacksMore = (work) => work.book.state === "outdated" || work.cover.changed || KINDS.some((k) => work.news[k].length);

/** Whether the program knows the file and it is still in its place. */
const hasFile = (work) => Boolean(window.bookweaveWindow) && work.file === "there";

/** What is known of the file the reader has. `good`: it is the book of now. */
function fileOf(work) {
  const row = key(work);
  if (running.get(row) === "download") return null;
  if (failed.has(row)) return { text: failed.get(row), look: "warn" };
  if (!window.bookweaveWindow) {
    if (!handed.has(row)) return null;
    const old = changed(work) && handed.get(row) !== Date.parse(work.saved) / 1000;
    const lacks = lacksMore(work) ? t.file.browserOld : t.file.browserBare;
    return { text: old ? lacks : t.file.browser, good: !old };
  }
  if (work.file === "gone") {
    const again = !["missing", "unreadable"].includes(work.book.state);
    return { text: again ? `${t.file.gone} ${t.file.again}` : t.file.gone };
  }
  const old = changed(work);
  const lacks = lacksMore(work) ? t.file.old : t.file.bare;
  return work.file ? { text: old ? lacks : t.file.there, good: !old } : null;
}

function fileLine(work) {
  const file = fileOf(work);
  if (!file) return null;
  const look = file.look ?? (file.good ? "good" : "");
  const tick = file.good ? byId("tick").content.cloneNode(true) : null;
  return el("p", { className: `file ${look} ${fresh === key(work) ? "fresh" : ""}` }, tick, el("span", {}, file.text));
}

const build = (work) =>
  withRow(work, "build", async () => {
    await call(`${address(work)}/book`, [], { method: "POST" });
    tell(t.built(work.title));
  });

// Covers

/** Shows the author's pictures and the drawn cover as they will look in the book, and
 * returns what the reader has chosen, or null. `ready` has the last word before that. */
async function pickCover(work, more = 0, ready = () => true) {
  const offer = await whole((await call(`${address(work)}/covers`)).json());
  const many = offer.pictures.length > 1;
  const covers = offer.pictures.map((picture, i) => ({
    name: String(picture.key),
    text: t.coverPicture(many ? i + 1 : 0),
    image: el("img", { src: `${address(work)}/covers/${picture.key}`, alt: picture.about }),
  }));
  covers.push({ name: "drawn", text: t.coverDrawn, image: el("img", { src: `${address(work)}/covers/drawn`, alt: "" }) });
  // Complete from the start, so that nothing moves under the finger.
  await Promise.all(covers.map(({ image }) => image.decode().catch(() => {})));
  if (!(await ready())) return null;
  const shown = offer.pictures.map((picture) => ["cover", picture.key]);
  await call(`${address(work)}/covers/seen`, shown, { method: "POST" });
  const chosen = String(offer.chosen ?? "drawn");
  return askCover(t, { title: offer.title, chosen, bare: offer.bare, covers, more });
}

async function takeCover(work, name) {
  const before = work.saved;
  const sent = await call(`${address(work)}/covers`, [["cover", name]], { method: "POST" });
  const { work: now } = await whole(sent.json());
  if (now.saved !== before) tell(t.coverTaken(work.title));
}

const chooseCover = (work) =>
  withRow(work, "cover", async () => {
    const answer = await pickCover(work);
    if (answer) await takeCover(work, answer.cover);
  });

/** Nothing else is under way, and the reader is not writing. */
const quiet = () =>
  !document.hidden &&
  !document.querySelector("dialog[open]") &&
  !(batches || running.size || sending || updating()) &&
  !byId("link").value &&
  byId("help").hidden;

let offering = false;

/** Asks by itself about the covers of new works: once, and about the next one only if
 * the reader goes on. The others have a mark in their rows then. */
async function offerCovers() {
  const waiting = list?.works.filter((work) => work.cover.offer === "ask") ?? [];
  if (!waiting.length || offering || !quiet()) return;
  offering = true;
  let asked = false;
  try {
    for (const [i, work] of waiting.entries()) {
      const ready = async () => {
        if (!quiet()) return false;
        if (!i) await call("/api/covers/asked", [], { method: "POST" });
        asked = true;
        return true;
      };
      const answer = await pickCover(work, waiting.length - i - 1, ready);
      if (answer) await withRow(work, "cover", () => takeCover(work, answer.cover));
      if (!answer?.next) break;
    }
  } catch {
    // Nobody has asked for this. The row still has the way to choose.
  }
  offering = false;
  if (asked) load();
}

/** An order about the work on its site. The server only takes it. */
const order = (work, action, path = action, method = "POST") =>
  withRow(work, action, async () => {
    await call(`${address(work)}/${path}`, [], { method });
    if (method === "DELETE") withdrawn.add(key(work));
  });

const answer = (work) =>
  withRow(work, "answer", async () => {
    let question = await whole((await call(`${address(work)}/question`)).json());
    for (;;) {
      // Without chapters nothing is unclear any more, and the answer saves the work.
      const chosen = question.chapters.length ? await askChapters(t, question, t.inLoaded) : [];
      if (!chosen) return;
      try {
        await call(`${address(work)}/question`, chosen.map((c) => ["chapter", c]), { method: "POST" });
        return tell(t.answered(question.title));
      } catch (error) {
        if (error.code !== "unclear_chapters") throw error;
        question = error.more;
      }
    }
  });

/** Deletes the work with its chapters, if the user is sure. */
const remove = (work) =>
  withRow(work, "remove", async () => {
    if (!(await askRemove(t, work.title))) return;
    try {
      await call(address(work), [], { method: "DELETE" });
    } catch (error) {
      // Already removed in another window.
      if (error.code !== "no_work") throw error;
    }
    for (const known of [open, failed, handed]) known.delete(key(work));
    tell(t.removedWork(work.title));
  });

/** With a work: loads it too, in the same call, so that nothing else is asked for it. */
const setAdult = async (yes, work) => {
  const load = work ? [["load", key(work)]] : [];
  await call("/api/settings", [["adult", yes ? "yes" : "no"], ...load], { method: "POST" });
  tell(yes ? t.adultOn : t.adultOff);
};

const allowAdult = (work) =>
  withRow(work, "allow", async () => {
    if (await askAdult(t)) await setAdult(true, work);
  });

// The list

const name = (work) => work.title ?? t.unloaded(work.id);

const chapterLine = (c) => el("li", { dir: "auto" }, c.title || t.chapter(c.number));

function news(work) {
  const lists = work.news;
  // Every chapter is new: the book was never downloaded.
  const fresh = lists.added.length === work.chapters;
  const tags = fresh ? [t.newBook, ...counts({ ...lists, added: [] })] : counts(lists);
  const tag = (there, text) => (there && !fresh ? el("span", { className: "tag" }, text) : null);
  const more = [tag(work.cover.changed, t.coverChanged), tag(work.pictures.changed, t.pictures.changed)].filter(Boolean);
  if (!tags.length && more.length) return el("p", { className: "quiet tags" }, ...more);
  if (!tags.length) {
    // Beside "The book is not up to date" this would only confuse.
    const other = found(work).length || work.follow.question || problemOf(work);
    return t.states[work.book.state] || other ? null : el("p", { className: "muted quiet" }, t.noNews);
  }
  const details = el(
    "details",
    { open: open.has(key(work)) },
    el(
      "summary",
      { "data-focus": `${key(work)} news` },
      el("span", { className: "tags" }, ...tags.map((text) => el("span", { className: "tag" }, text)), ...more),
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

const ACTIONS = {
  download,
  show: showFile,
  build,
  answer,
  allow: allowAdult,
  update: (work) => order(work, "update", "load"),
  check: (work) => order(work, "check"),
  follow: (work) => order(work, "follow"),
  unfollow: (work) => order(work, "unfollow", "follow", "DELETE"),
  remove,
  cover: chooseCover,
};

function button(work, action, text, { look = "", off = false } = {}) {
  const doing = running.get(key(work));
  const busy = doing === action && { download: t.downloading, build: t.building }[action];
  const label = busy || text;
  const disabled = off || Boolean(doing);
  return el(
    "button",
    {
      type: "button",
      className: busy ? `${look} busy` : look,
      "aria-label": t.of(label, name(work)),
      "aria-disabled": String(disabled),
      "data-focus": `${key(work)} ${action}`,
      onclick: () => disabled || ACTIONS[action](work),
    },
    label,
  );
}

const muted = (text) => el("p", { className: "muted" }, text);

/** The pictures of the text that are not in the book, and why. */
function pictures({ pictures: { loading, missing, left_out } }) {
  const says = [loading && t.pictures.loading, missing && t.pictures.missing(missing), left_out && t.pictures.leftOut(left_out)];
  const lines = says.filter(Boolean).map(muted);
  return lines.length ? el("div", { className: "on-site" }, ...lines) : null;
}

/** What the site has and the book does not. */
function found(work) {
  const { found: there } = work.follow;
  if (!there) return [];
  const lines = ["new", "gone", "returned"].filter((k) => there[k]).map((k) => t.onSite[k](there[k]));
  return there.possible_correction ? [...lines, t.onSite.possible_correction] : lines;
}

/** The problem of the work itself. That of the site is told once for all. */
function problemOf(work) {
  const { problem } = work.follow;
  if (!problem) return null;
  // Allowed since then, and not asked for again.
  if (problem.code === "adult" && list.loads_adult) return { ...problem, message: t.adultAgain };
  return problem.of_the_site && goesOn(work) ? null : problem;
}

/** BookWeave tries again on its own. */
const goesOn = ({ follow, title }) => Boolean(follow.wanted || (follow.followed && title !== undefined));

/** What is known of the work on its site: found, waiting, failed. */
function onSite(work) {
  const { follow } = work;
  const there = found(work);
  const problem = problemOf(work);
  const parts = [];
  const tag = (text, look) => el("span", { className: `tag ${look}` }, text);
  if (there.length) {
    parts.push(el("span", { className: "tags" }, ...there.map((text) => tag(text, "there"))));
    const { gone } = follow.found;
    const more = there.length > (gone ? 1 : 0);
    const updates = !follow.wanted && !follow.question && problem?.code !== "adult";
    if (more && updates) parts.push(muted(t.notInBook));
    if (gone) parts.push(muted(t.keepsGone(gone)));
  }
  if (follow.question) parts.push(el("div", {}, tag(t.needsAnswer, "warn"), muted(t.needsAnswerWhy)));
  if (follow.wanted) {
    // A time that has passed: the site itself makes it wait, see the line above the list.
    const failed = follow.problem && new Date(follow.next ?? 0) > Date.now();
    const next = failed ? muted(`${t.lastFailed} ${t.nextTry(moment(follow.next))}`) : null;
    parts.push(el("div", {}, tag(t.waits[follow.wanted], ""), next));
  } else if (problem) {
    const needs = problem.code === "adult" && !list.loads_adult ? t.needsAdult : t.failed;
    parts.push(el("div", {}, tag(needs, "warn"), muted(problem.message)));
  } else if (follow.problem?.of_the_site) {
    parts.push(muted(t.lastFailed));
  }
  if (follow.damaged) {
    const { details, chapters } = follow.damaged;
    const places = [details && t.details, chapters.length && t.lostChapters(chapters)].filter(Boolean);
    parts.push(muted(t.lostEmail(places.join(", "))));
  }
  return parts.length ? el("div", { className: "on-site" }, ...parts) : null;
}

/** Quiet: whether BookWeave looks for new chapters, and when it did. */
function following(work) {
  const { follow } = work;
  const quiet = (action, text, off) => button(work, action, text, { look: "quiet", off });
  if (!follow.followed) {
    const cancel = follow.wanted ? quiet("unfollow", t.cancelOrder) : null;
    return el("div", { className: "following" }, muted(t.notFollowed), quiet("follow", t.follow), cancel);
  }
  const says = [follow.checked ? t.checked(moment(follow.checked)) : t.followed];
  if (follow.checked && !follow.compared && !follow.question) says.push(t.fromFile);
  return el(
    "div",
    { className: "following" },
    muted(says.join(" ")),
    quiet("check", t.check, Boolean(follow.wanted)),
    quiet("unfollow", t.unfollow),
  );
}

/** A link whose work has not been loaded yet. */
function linkRow(work) {
  const { follow } = work;
  const actions = [];
  if (follow.problem?.code === "adult" && !list.loads_adult) actions.push(button(work, "allow", t.allowAdult, { look: "primary" }));
  else if (follow.question) actions.push(button(work, "answer", t.answer, { look: "primary" }));
  else if (!follow.wanted) actions.push(button(work, "update", t.tryAgain));
  actions.push(button(work, "unfollow", t.remove));
  return el(
    "li",
    { className: "row" },
    el("div", {}, el("h2", {}, name(work)), muted(t.unloadedAbout), onSite(work)),
    el("div", { className: "side" }, el("div", { className: "actions" }, ...actions)),
  );
}

/** What to do with the work on its site. */
function siteButton(work) {
  const { follow } = work;
  if (follow.question) return button(work, "answer", t.answer, { look: "primary" });
  if (follow.wanted === "load") return button(work, "update", t.queued, { off: true });
  if (follow.problem?.code === "adult" && !list.loads_adult) return button(work, "allow", t.allowAdult);
  return button(work, "update", t.update, { look: found(work).length ? "primary" : "" });
}

function row(work) {
  const { state, message } = work.book;
  // One button stands out: what brings the user on.
  const there = work.follow.question || (found(work).length && work.follow.wanted !== "load");
  const main = (action, text, primary) => button(work, action, text, { look: primary && !there ? "primary" : "" });
  const again = () => button(work, "download", t.downloadAgain, { look: "quiet" });
  // The reader has the book already: next comes the file, not another copy.
  const settled = fileOf(work)?.good || (hasFile(work) && !changed(work));
  const file = hasFile(work) ? [main("show", t.showFile, settled && ["ready", "waiting"].includes(state))] : [];
  const newest = settled ? [again(), ...file] : [...file, main("download", t.download, true)];
  const buttons = {
    ready: () => newest,
    waiting: () => newest,
    outdated: () => [...file, main("download", t.downloadOld), main("build", t.build, true)],
    missing: () => [...file, main("build", t.build, true)],
    unreadable: () => [...file, main("build", t.build, true)],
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
      pictures(work),
      onSite(work),
      following(work),
      // On a line of its own, away from what is pressed often.
      el(
        "div",
        { className: "remove" },
        work.cover.offer === "new" ? el("span", { className: "tag there" }, t.coverNew) : null,
        work.cover.offer ? button(work, "cover", t.cover, { look: "quiet" }) : null,
        button(work, "remove", t.removeLoaded, { look: "quiet" }),
      ),
    ),
    el("div", { className: "side" }, el("div", { className: "actions" }, siteButton(work), ...buttons[state]()), fileLine(work)),
  );
}

function content() {
  if (trouble) {
    const retry = el("button", { type: "button", onclick: load, "data-focus": "retry" }, t.retry);
    return el("div", { className: "card empty", role: "alert" }, el("p", {}, trouble), retry);
  }
  const { works, links } = list;
  if (works.length || links.length) {
    return el("ul", { className: "card", role: "list" }, ...links.map(linkRow), ...works.map(row));
  }
  return el(
    "div",
    { className: "card empty" },
    el("h2", {}, t.emptyTitle),
    el("p", {}, t.emptyFirst),
    el("p", {}, t.emptyIntro),
    el("ol", {}, ...t.emptySteps.map((step) => el("li", {}, step))),
    el("a", { className: "quiet", href: "#help", "data-focus": "help" }, t.helpMore),
  );
}

/** One line for the whole site: why it takes so long, and until when. */
function siteLine() {
  const place = byId("site");
  const says = [];
  if (list) {
    const { state, until, message } = list.site;
    const all = [...list.works, ...list.links].map((work) => work.follow);
    const waits = all.filter((f) => f.wanted);
    // Some messages end with a detail of the system.
    if (message) says.push(/[.!?]$/.test(message) ? message : `${message}.`);
    // Without a wait of the site itself, each order has its own next attempt.
    const next = waits.filter((f) => f.problem?.of_the_site && new Date(f.next ?? 0) > Date.now()).map((f) => f.next).sort()[0];
    if (message && !until && next) says.push(t.nextTry(moment(next)));
    if (until) says.push((state === "given_up" ? t.notBefore : t.nextTry)(moment(until)));
    if (waits.length && state !== "stopped") says.push(message ? t.hours : t.asking, inTerminal ? t.mayCloseAddress : t.mayClose);
    place.classList.toggle("warn", Boolean(message));
  }
  // A screen reader reads every change aloud.
  const text = says.join(" ");
  if (place.textContent !== text) place.textContent = text;
}

function show() {
  if (!list && !trouble) return;
  siteLine();
  // With the day, for "today", and with the attempts whose time has passed.
  const passed = list?.works.concat(list.links).map((w) => new Date(w.follow.next ?? 0) <= Date.now());
  const now = JSON.stringify([lang, list, trouble, [...running], [...failed], [...handed], new Date().toDateString(), passed]);
  if (now === shown) return;
  shown = now;
  const books = byId("books");
  const focused = books.contains(document.activeElement) ? document.activeElement.dataset.focus : null;
  books.replaceChildren(content());
  if (!running.has(fresh)) fresh = "";
  if (focused) focusOn(focused);
}

function focusOn(focused) {
  const all = [...byId("books").querySelectorAll("[data-focus]")];
  const [row, action] = focused.split(" ");
  // The button may have become another one.
  const next = { follow: "unfollow", unfollow: "follow", answer: "update", allow: "update", build: "download", show: "download" };
  const find = (name) => all.find((e) => e.dataset.focus === `${row} ${name}`);
  const same = find(action) ?? find(next[action]);
  const near = all.findLast((e) => e.dataset.focus.startsWith(`${row} `));
  (same ?? near ?? byId("add")).focus();
}

// What the user does

byId("link-form").onsubmit = (event) => {
  event.preventDefault();
  addLink();
};
byId("link").oninput = () => linkError("");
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
byId("settings").onclick = async () => {
  let adult = null;
  let notify = null;
  let pictures = null;
  try {
    ({ loads_adult: adult, notifications: notify, pictures } = await whole((await call("/api/settings")).json()));
  } catch {
    // The language can be chosen all the same.
  }
  const before = chosenLanguage();
  const openSettings = () => call("/api/notifications/settings", [], { method: "POST" }).catch((error) => tell(error.message, { warn: true }));
  const chosen = await askSettings(t, { language: before, adult, notify, pictures, openSettings });
  if (!chosen) return;
  clear();
  if (chosen.language !== before) {
    localStorage.setItem("language", chosen.language);
    chooseLanguage();
    linkError("");
    showUpdate();
    tellLanguage(call, lang);
  }
  // On, but macOS has not asked yet: saving brings its question.
  const asks = chosen.notify && notify?.system === "unasked";
  const turned = notify && chosen.notify !== null && (chosen.notify !== notify.on || asks);
  if (chosen.adult !== adult || chosen.pictures !== pictures || turned) leaveHelp();
  try {
    if (turned) {
      await call("/api/settings", [["notifications", chosen.notify ? "yes" : "no"]], { method: "POST" });
      tell(asks ? t.notifyAsks : chosen.notify ? t.notifyOn : t.notifyOff);
    }
    if (chosen.pictures !== pictures) {
      await call("/api/settings", [["pictures", chosen.pictures ? "yes" : "no"]], { method: "POST" });
      tell(chosen.pictures ? t.pictures.on : t.pictures.off);
    }
    if (chosen.adult !== adult) await setAdult(chosen.adult);
  } catch (error) {
    tell(error.message, { warn: true });
  }
  load();
};
addEventListener("hashchange", () => showHelp(lang));
// A book may have become free, or another window has changed the list.
document.addEventListener("visibilitychange", () => {
  if (document.hidden) clearTimeout(timer);
  else if (running.size) lookAgain();
  else load();
});

chooseLanguage();
watchUpdates({
  texts: () => t,
  call,
  tell: (...message) => {
    leaveHelp();
    tell(...message);
  },
  busy: () => Boolean(batches || running.size || sending || byId("question").open),
});
tellLanguage(call, lang);
leadToNews(load);
load();

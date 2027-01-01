// The help, shown in the place of the list. Its address is "#help", and each
// part has its own, so that "back" works and the list stays as it is.

import { HELP } from "./help-texts.js";
import { el } from "./questions.js";
import { TEXTS } from "./texts.js";

const list = document.getElementById("list");
const help = document.getElementById("help");
let shownIn = ""; // the language
let last = null; // the part that was asked for
let scrolled = 0; // where the list was

function item(part, h) {
  if (typeof part === "string") return el("p", {}, part);
  const lines = (tag, all) => el(tag, {}, ...all.map((line) => el("li", {}, line)));
  if (part.steps) return lines("ol", part.steps);
  if (part.list) return lines("ul", part.list);
  if (part.place) return el("p", { className: "place", translate: false }, part.place);
  if (part.more) return el("details", {}, el("summary", {}, part.more), text(part.body, h));
  const [name, href] = part.link;
  if (href.startsWith("#")) return el("p", {}, el("a", { className: "quiet", href }, name));
  const note = el("span", { className: "visually-hidden" }, ` (${h.newTab})`);
  return el("p", {}, el("a", { className: "quiet", href, target: "_blank", rel: "noopener noreferrer" }, name, note));
}

const text = (body, h) => el("div", { className: "text" }, ...body.map((part) => item(part, h)));

/** One button for all answers: not every browser opens the one it has found. */
function allAnswers(h, answers) {
  const button = el("button", { type: "button" });
  const closed = () => answers.some((answer) => !answer.open);
  const name = () => (button.textContent = closed() ? h.showAll : h.hideAll);
  button.onclick = () => {
    const open = closed();
    for (const answer of answers) answer.open = open;
    name();
  };
  for (const answer of answers) answer.addEventListener("toggle", name);
  name();
  return button;
}

function build(lang) {
  const h = HELP[lang](TEXTS[lang]);
  const { manual, questions } = h;
  const open = new Set([...help.querySelectorAll("details[id][open]")].map((d) => d.id));
  const steps = manual.parts.map(({ id, title, body }, i) =>
    el("section", { id, className: "part" }, el("h3", { tabIndex: -1 }, `${i + 1}. ${title}`), text(body, h)),
  );
  const answers = questions.parts.map(({ id, title, body }) =>
    el("details", { id, className: "part", open: open.has(id) }, el("summary", {}, el("h3", {}, title)), text(body, h)),
  );
  const jump = ({ id, title }) => el("a", { className: "quiet", href: `#${id}` }, title);
  help.replaceChildren(
    el("a", { className: "quiet", href: "#" }, h.back),
    el("h1", { tabIndex: -1 }, h.title),
    el("p", {}, manual.about),
    el("nav", { className: "jumps", "aria-label": h.title }, jump(manual), jump(questions)),
    el("h2", { id: manual.id, tabIndex: -1 }, manual.title),
    el("div", { className: "card" }, ...steps),
    el("h2", { id: questions.id, tabIndex: -1 }, questions.title),
    allAnswers(h, answers),
    el("div", { className: "card answers" }, ...answers),
  );
  shownIn = lang;
}

/** Shows what the address asks for: the help, a part of it, or the list. */
export function showHelp(lang) {
  const asked = location.hash.slice(1);
  const wanted = asked === "help" || asked.startsWith("help-");
  const was = !help.hidden;
  if (wanted && shownIn !== lang) build(lang);
  document.title = wanted ? `${TEXTS[lang].help} – BookWeave` : "BookWeave";
  if (!wanted && !was) return;
  if (wanted && !was) scrolled = scrollY;
  help.hidden = !wanted;
  list.hidden = wanted;
  if (!wanted) {
    scrollTo(0, scrolled);
    document.getElementById("open-help").focus({ preventScroll: true });
    return;
  }
  // Only the language has changed: the reader stays where they are.
  if (was && asked === last) return;
  last = asked;
  goTo(asked);
}

function goTo(asked) {
  const part = asked === "help" ? null : document.getElementById(asked);
  if (!part) {
    scrollTo(0, 0);
    help.querySelector("h1").focus({ preventScroll: true });
    return;
  }
  if (part.matches("details")) part.open = true;
  part.scrollIntoView();
  const place = part.matches("h2") ? part : part.querySelector("summary, h3");
  place.focus({ preventScroll: true });
}

// The same link again changes no address, but the part may have been closed.
help.addEventListener("click", (event) => {
  const link = event.target.closest('a[href^="#help"]');
  if (link && link.hash === location.hash) {
    event.preventDefault();
    goTo(link.hash.slice(1));
  }
});

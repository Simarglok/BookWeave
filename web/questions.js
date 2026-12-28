// The two questions about a file (docs/api.md, Errors). Leaving one in any way
// means: do not add the file.

const dialog = document.getElementById("question");

/** An element. Texts go in as text only: they may come from a site. */
export function el(tag, set = {}, ...children) {
  const made = document.createElement(tag);
  for (const [name, value] of Object.entries(set)) {
    if (name in made) made[name] = value;
    else made.setAttribute(name, value);
  }
  made.append(...children.filter((c) => c != null));
  return made;
}

/** Shows the form and resolves with what `answer` gives at the end, or null. */
function ask(title, content, buttons, answer = () => true) {
  // The heading gets the focus, so that no answer is chosen in advance.
  const heading = el("h1", { id: "question-title", tabIndex: -1, autofocus: true }, title);
  const form = el("form", { noValidate: true }, heading, ...content, el("div", { className: "actions" }, ...buttons));
  dialog.replaceChildren(form);
  return new Promise((resolve) => {
    let result = null;
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      result = answer(form);
      if (result !== null) dialog.close();
    });
    dialog.addEventListener(
      "close",
      () => {
        dialog.replaceChildren();
        resolve(result);
      },
      { once: true },
    );
    dialog.showModal();
    heading.focus();
  });
}

const cancel = (text) => el("button", { type: "button", onclick: () => dialog.close() }, text);

/** Whether to take a file that is older than what is saved: true or null. */
export function askOlder(t, day, { title, saved, file }) {
  const content = [
    el("p", {}, el("strong", {}, t.older(title))),
    el("p", {}, t.olderSaved(day(saved)), el("br"), t.olderFile(day(file))),
    el("p", {}, t.olderEffect),
  ];
  return ask(t.olderTitle, content, [cancel(t.olderKeep), el("button", { type: "submit" }, t.olderTake)]);
}

/** Which saved chapters these are: ["3:17", "4:new"], or null. */
export function askChapters(t, { title, chapters }) {
  const choice = (chapter, value, text, more) =>
    el(
      "label",
      { className: "choice" },
      el("input", { type: "radio", name: `chapter-${chapter.number}`, value }),
      el("span", {}, text, el("span", { className: "begins", dir: "auto" }, more)),
    );
  const fields = chapters.map((chapter) =>
    el(
      "fieldset",
      {},
      el("legend", {}, t.unclearChapter(chapter.number, chapter.title)),
      el("p", { className: "begins", dir: "auto" }, chapter.begins),
      ...chapter.candidates.map((c) =>
        choice(chapter, String(c.key), t.isSaved(c.number, c.title) + (c.removed ? t.isGone : ""), c.begins),
      ),
      choice(chapter, "new", t.isNew, t.isNewEffect),
    ),
  );
  const error = el("p", { className: "error", role: "alert" });
  const buttons = [cancel(t.cancel), el("button", { type: "submit", className: "primary" }, t.save)];
  return ask(t.unclearTitle, [el("p", {}, t.unclear(title)), ...fields, error], buttons, (form) => {
    const chosen = new Map();
    const wrong = (chapter, text) => {
      error.textContent = text;
      const inputs = [...form.querySelectorAll(`[name="chapter-${chapter.number}"]`)];
      (inputs.find((i) => i.checked) ?? inputs[0]).focus();
      return null;
    };
    for (const chapter of chapters) {
      const value = new FormData(form).get(`chapter-${chapter.number}`);
      if (value === null) return wrong(chapter, t.choose);
      if (value !== "new" && [...chosen.values()].includes(value)) return wrong(chapter, t.twice);
      chosen.set(chapter.number, value);
    }
    return [...chosen].map(([number, value]) => `${number}:${value}`);
  });
}

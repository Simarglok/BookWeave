// The questions of the page. Leaving one in any way means: change nothing.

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

let last = Promise.resolve();

/** Shows the form and resolves with what `answer` gives at the end, or null.
 * One question at a time: a file that is still being sent may ask while
 * another question is open, and must not take its place under the finger. */
function ask(...question) {
  const answer = last.then(() => askNow(...question));
  last = answer.catch(() => {});
  return answer;
}

function askNow(title, content, buttons, answer = () => true) {
  // The heading gets the focus, so that no answer is chosen in advance; where
  // one answer is dangerous, the safe one.
  const heading = el("h1", { id: "question-title", tabIndex: -1, autofocus: true }, title);
  const form = el("form", { noValidate: true }, heading, ...content, el("div", { className: "actions" }, ...buttons));
  dialog.replaceChildren(form);
  return new Promise((resolve) => {
    let result = null;
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      result = answer(form, event.submitter);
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
    (form.querySelector("button.safe") ?? heading).focus();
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

/** Whether to delete the work with its chapters: true or null. */
export function askRemove(t, title) {
  // Read aloud with the heading: the focus is already behind it.
  const what = el(
    "div",
    { id: "question-about" },
    el("p", {}, el("strong", { dir: "auto" }, title)),
    ...t.removeWhat.map((text) => el("p", {}, text)),
  );
  const keep = cancel(t.removeKeep);
  keep.className = "safe";
  return ask(t.removeTitle, [what], [keep, el("button", { type: "submit" }, t.removeYes)]);
}

/** Which saved chapters these are: ["3:17", "4:new"], or null. */
export function askChapters(t, { title, chapters }, words = t.inFile) {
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
      el("legend", {}, words.chapter(chapter.number, chapter.title)),
      el("p", { className: "begins", dir: "auto" }, chapter.begins),
      ...chapter.candidates.map((c) =>
        choice(chapter, String(c.key), t.isSaved(c.number, c.title) + (c.removed ? t.isGone : ""), c.begins),
      ),
      choice(chapter, "new", t.isNew, t.isNewEffect),
    ),
  );
  const error = el("p", { className: "error", role: "alert" });
  const buttons = [cancel(words.cancel), el("button", { type: "submit", className: "primary" }, t.save)];
  return ask(t.unclearTitle, [el("p", {}, words.unclear(title)), ...fields, error], buttons, (form) => {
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

/** Which cover the book gets: { cover: "drawn" or the number of a picture, next }, or
 * null. `covers` are [{ name, text, image }], as they will look; `more`: so many other
 * books wait for the same question, and with `next` the reader goes on to them; `bare`:
 * the book of now has no cover at all. */
export function askCover(t, { title, chosen, bare, covers, more }) {
  const choices = covers.map(({ name, text, image }) =>
    el(
      "label",
      { className: "choice" },
      image,
      el(
        "span",
        {},
        el("input", { type: "radio", name: "cover", value: name, checked: name === chosen }),
        el("span", {}, text, name === chosen && !bare ? el("span", { className: "begins" }, t.coverNow) : null),
      ),
    ),
  );
  const take = (text, value, look) => el("button", { type: "submit", value, className: look }, text);
  const buttons = [cancel(t.close), take(t.coverTake, "", more ? "" : "primary")];
  if (more) buttons.push(take(t.coverNext, "next", "primary"));
  const content = [
    el("p", {}, t.coverWhat(title, covers.length - 1)),
    el("fieldset", { className: "covers", "aria-labelledby": "question-title" }, ...choices),
    el("p", { className: "muted" }, more ? `${t.coverMore(more)} ${t.coverLater}` : t.coverLater),
  ];
  return ask(t.coverTitle, content, buttons, (form, pressed) => ({
    cover: form.elements.cover.value,
    next: pressed?.value === "next",
  }));
}

/** Whether to confirm to the site that the user wants works for adults. */
export function askAdult(t) {
  const content = t.adultWhat.map((text) => el("p", {}, text));
  return ask(t.adultTitle, content, [
    cancel(t.adultLater),
    el("button", { type: "submit", className: "primary" }, t.adultYes),
  ]);
}

/** The notifications, as a part of the settings. `state` is null where there are none. */
function notifications(t, state, openSettings) {
  if (!state) return null;
  if (state.system === "impossible") return el("p", { className: "muted" }, t.notifyImpossible);
  const choice = el(
    "label",
    { className: "choice" },
    el("input", { type: "checkbox", name: "notifications", checked: state.on }),
    el("span", {}, t.notify, el("span", { className: "begins" }, t.notifyWhat)),
  );
  if (state.system === "unasked" && state.on) return el("div", {}, choice, el("p", {}, t.notifyUnasked));
  if (state.system !== "denied") return choice;
  const open = el("button", { type: "button", onclick: openSettings }, t.notifyOpen);
  return el("div", {}, choice, el("p", {}, mac ? t.notifyDeniedMac : t.notifyDeniedWindows), open);
}

const mac = navigator.platform.startsWith("Mac");

/** The chosen language, "" for the system's, whether to load pictures and works
 * for adults. `adult` and `pictures` are null when the server did not say what is set. */
export function askSettings(t, { language, adult, notify, pictures, openSettings }) {
  const languages = [
    ["", t.systemLanguage, ""],
    ["ru", "Русский", "ru"],
    ["en", "English", "en"],
  ].map(([value, text, lang]) => el("option", { value, lang, selected: value === language }, text));
  const tick = (name, checked, text, more) =>
    checked === null
      ? null
      : el(
          "label",
          { className: "choice" },
          el("input", { type: "checkbox", name, checked }),
          el("span", {}, text, el("span", { className: "begins" }, more)),
        );
  const content = [
    el("label", { className: "field" }, t.language, el("select", { name: "language" }, ...languages)),
    notifications(t, notify, openSettings),
    tick("pictures", pictures, t.pictures.load, t.pictures.what),
    tick("adult", adult, t.adult, t.adultWhat.join(" ")),
  ].filter(Boolean);
  const buttons = [cancel(t.cancel), el("button", { type: "submit", className: "primary" }, t.save)];
  return ask(t.settings, content, buttons, (form) => ({
    language: form.elements.language.value,
    adult: adult === null ? null : form.elements.adult.checked,
    pictures: form.elements.pictures?.checked ?? null,
    notify: form.elements.notifications?.checked ?? null,
  }));
}

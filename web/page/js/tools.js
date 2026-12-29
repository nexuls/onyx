// The tools of a guest with control, and what the hand does with them on the slide. All of it
// goes to the speaker's computer, which draws it. Nothing appears here before that.
import { icon } from "./icons.js";
import { COLORS, Ink, LINE } from "./ink.js";

const $ = (id) => document.getElementById(id);

const TOOLS = [
  ["laser", "Laser", "L", ["M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20", "M12 6a6 6 0 1 0 0 12a6 6 0 1 0 0-12", "M12 10a2 2 0 1 0 0 4a2 2 0 1 0 0-4"]],
  ["pen", "Pen", "D", ["M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"]],
  ["eraser", "Eraser", "E", ["M21 21H8a2 2 0 0 1-1.42-.587l-3.994-3.999a2 2 0 0 1 0-2.828l10-10a2 2 0 0 1 2.829 0l5.999 6a2 2 0 0 1 0 2.828L12.834 21", "m5.082 11.09 8.828 8.828"]],
  ["text", "Text", "T", ["M12 4v16", "M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2", "M9 20h6"]],
  ["shape", "Shapes", "R", null],
];
const FIGURES = {
  line: ["Line", ["M22 2 2 22"]],
  arrow: ["Arrow", ["M13 5H19V11", "M19 5L5 19"]],
  rectangle: ["Rectangle", ["M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z"]],
  ellipse: ["Ellipse", ["M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20"]],
};
const STEPS = [
  ["undo", "Undo", ["M9 14 4 9l5-5", "M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11"]],
  ["redo", "Redo", ["m15 14 5-5-5-5", "M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13"]],
];
/// The height of letters, as a part of the shorter side of a slide. The host has the same.
const LETTERS = { thin: 0.04, medium: 0.06, thick: 0.09 };

const capital = (word) => word[0].toUpperCase() + word.slice(1);
const draws = (tool) => tool !== null && tool !== "laser";

export class Tools {
  #tool = null;
  #look = { tint: "red", thickness: "medium", figure: "arrow" };
  #isDown = false;
  #isPointing = false;
  #writing = null;
  #shown = null;
  #touch;
  #redraw;

  /// `touch` gets what the hand does, and `redraw` has to call `draw` again.
  constructor(touch, redraw) {
    this.#touch = touch;
    this.#redraw = redraw;
    this.ink = new Ink($("ink"));
    const now = $("now");
    now.addEventListener("pointerdown", (event) => this.#down(event));
    now.addEventListener("pointermove", (event) => this.#move(event));
    for (const end of ["pointerup", "pointercancel"]) now.addEventListener(end, (event) => this.#up(event));
    now.addEventListener("pointerleave", () => this.#point(null));
    now.addEventListener("click", (event) => this.#click(event));
    const field = $("writing");
    field.addEventListener("blur", () => this.#write());
    field.addEventListener("input", () => this.#fit());
    field.addEventListener("keydown", ({ key }) => {
      if (key === "Escape") this.#stop();
      if (key === "Enter") this.#write();
    });
    this.#buttons();
  }

  // The buttons

  #buttons() {
    const button = (group, { words, title = words, value, content }, press) => {
      const it = document.createElement("button");
      it.append(...content);
      it.title = title;
      if (value) it.dataset.value = value;
      it.setAttribute("aria-label", words);
      it.addEventListener("click", press);
      group.append(it);
    };
    for (const [value, words, key, paths] of TOOLS) {
      const content = [icon(paths ?? FIGURES.arrow[1])];
      button($("tool"), { words, title: `${words} (${key})`, value, content }, () => this.take(value));
    }
    const choice = (id, key, value, words, content) =>
      button($(id), { words, value, content }, () => {
        this.#look[key] = value;
        this.#redraw();
      });
    for (const [value, [words, paths]] of Object.entries(FIGURES)) choice("figure", "figure", value, words, [icon(paths)]);
    for (const [value, color] of Object.entries(COLORS)) {
      const dot = document.createElement("i");
      dot.style.background = color;
      choice("tint", "tint", value, capital(value), [dot]);
    }
    for (const value of Object.keys(LETTERS)) choice("thickness", "thickness", value, capital(value), [document.createElement("i")]);
    for (const [step, words, paths] of STEPS) button($("steps"), { words, content: [icon(paths)] }, () => this.#touch(step));
    button($("steps"), { words: "Clear slide", content: ["Clear"] }, () => this.#touch("clear"));
  }

  /// Takes a tool, or puts it away if it is in the hand already.
  take(tool) {
    this.#lift();
    this.#point(null);
    this.#tool = this.#tool === tool ? null : tool;
    this.#redraw();
  }

  /// Whether the key was a command for the hand.
  key({ key, ctrlKey, metaKey, altKey, shiftKey }) {
    if (altKey || !this.#shown?.canTouch) return false;
    const letter = key.toLowerCase();
    if (ctrlKey || metaKey) {
      const step = letter === "y" || (letter === "z" && shiftKey) ? "redo" : letter === "z" && "undo";
      if (step) this.#touch(step);
      return Boolean(step);
    }
    const tool = TOOLS.find(([, , its]) => its.toLowerCase() === letter)?.[0];
    if (key === "Escape" && this.#tool) this.take(this.#tool);
    else if (tool) this.take(tool);
    else if (letter === "c") this.#touch(shiftKey ? "clear_all" : "clear");
    else return false;
    return true;
  }

  draw(guest, deck) {
    const { slide } = guest.state.shown.view;
    if (!guest.canTouch || (this.#shown && this.#shown.slide !== slide)) {
      // What was begun ends where the speaker's computer ends it.
      [this.#isDown, this.#isPointing] = [false, false];
      this.#stop();
    }
    if (!guest.canTouch) this.#tool = null;
    this.#shown = { slide, canTouch: guest.canTouch, board: guest.board };
    this.ink.draw(guest.board, slide, deck.size(slide), this.#writing?.old);
    $("tools").hidden = !guest.canTouch;
    const tool = this.#tool;
    if (tool) $("now").dataset.tool = tool;
    else delete $("now").dataset.tool;
    $("options").hidden = !draws(tool);
    $("figure").hidden = tool !== "shape";
    for (const id of ["tint", "thickness"]) $(id).hidden = tool === "eraser";
    for (const [id, value] of Object.entries({ tool, ...this.#look })) {
      for (const it of $(id).children) it.setAttribute("aria-pressed", String(it.dataset.value === value));
    }
  }

  // The hand

  #brush() {
    const { tint, thickness, figure } = this.#look;
    if (this.#tool === "eraser") return "eraser";
    return this.#tool === "pen" ? { pen: { tint, thickness } } : { shape: { figure, tint, thickness } };
  }

  #down(event) {
    const isMain = event.isPrimary && event.button === 0;
    if (!this.#tool || !isMain || event.target === $("writing")) return;
    const { at, isOn } = this.ink.locate(event);
    if (this.#tool === "laser") return this.#point(isOn ? at : null);
    if (this.#tool === "text" || !isOn) return;
    // The rest of the line comes here, also from beside the slide.
    $("now").setPointerCapture(event.pointerId);
    this.#isDown = true;
    this.#touch({ press: { brush: this.#brush(), at } });
  }

  #move(event) {
    if (!event.isPrimary) return;
    if (this.#tool === "laser") {
      const { at, isOn } = this.ink.locate(event);
      return this.#point(isOn ? at : null);
    }
    if (!this.#isDown) return;
    // A quick hand is in more places than there are pictures in a second.
    const all = event.getCoalescedEvents?.() ?? [];
    for (const it of all.length ? all : [event]) {
      this.#touch({ pull: { to: [this.ink.locate(it).at], even: event.shiftKey } });
    }
  }

  #up(event) {
    this.#lift();
    // A finger that is gone points at nothing.
    if (event.pointerType !== "mouse") this.#point(null);
  }

  #lift() {
    if (this.#isDown) this.#touch("lift");
    this.#isDown = false;
  }

  #point(at) {
    if (!at && !this.#isPointing) return;
    this.#isPointing = Boolean(at);
    this.#touch({ point: at });
  }

  // Words

  #click(event) {
    if (this.#tool !== "text" || event.target === $("writing")) return;
    const { at, isOn } = this.ink.locate(event);
    if (!isOn) return;
    const { slide, board } = this.#shown;
    const old = board.on(slide).findLast((it) => it.t === "text" && isIn(it, at));
    const { tint, thickness } = this.#look;
    const height = old?.height ?? LETTERS[thickness] * Math.min(...this.ink.size);
    // The hand points at the middle of the line.
    const corner = old?.at ?? [at[0], Math.max(0, Math.round(at[1] - (height * LINE) / 2))];
    this.#writing = { at: corner, tint: old?.tint ?? tint, thickness, height, old };
    const field = $("writing");
    field.value = old?.words ?? "";
    field.hidden = false;
    field.style.color = COLORS[this.#writing.tint];
    this.#fit();
    field.focus();
    this.#redraw();
  }

  /// The field stands where the words will be, and is as large.
  #fit() {
    if (!this.#writing) return;
    const { at, height } = this.#writing;
    const [field, scale] = [$("writing"), this.ink.scale];
    const [paper, room] = [this.ink.place.firstChild.getScreenCTM(), $("now").getBoundingClientRect()];
    field.style.fontSize = `${height * scale}px`;
    field.style.left = `${paper.e + at[0] * scale - room.left}px`;
    field.style.top = `${paper.f + at[1] * scale - room.top}px`;
    field.style.width = `${(this.#length(field.value) + height * 3) * scale}px`;
  }

  #length(words) {
    const context = document.createElement("canvas").getContext("2d");
    context.font = `100px ${getComputedStyle($("writing")).fontFamily}`;
    return Math.round((context.measureText(words).width / 100) * this.#writing.height);
  }

  #write() {
    if (!this.#writing) return;
    const { at, tint, thickness, old } = this.#writing;
    const words = $("writing").value.trim();
    if (words !== (old?.words ?? "")) {
      const length = this.#length(words);
      this.#touch({ write: { at, words: words || null, tint, thickness, length, instead: old?.at ?? null } });
    }
    this.#stop();
  }

  #stop() {
    if (!this.#writing) return;
    this.#writing = null;
    $("writing").hidden = true;
    this.#redraw();
  }
}

/// Whether a place is on these words.
function isIn({ at, length, height }, [x, y]) {
  return x >= at[0] && y >= at[1] && x <= at[0] + length && y <= at[1] + height * LINE;
}

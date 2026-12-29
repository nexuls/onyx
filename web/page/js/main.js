// The page: connects what is pressed, what arrives and what is shown.
import { Deck } from "./deck.js";
import { Pieces } from "./frame.js";
import { Guest } from "./guest.js";
import * as screen from "./screen.js";
import { readCode } from "./secret.js";
import { Ended, Wire } from "./wire.js";
import { Tools } from "./tools.js";
import * as words from "./words.js";

const $ = (id) => document.getElementById(id);
const now = () => performance.now();

/// What the hand does is sent that often at most, in milliseconds.
const PAUSE = 30;

/// The visit that goes on, or null.
let visit = null;
/// They outlive a visit, like all buttons.
const tools = new Tools(
  (touch) => visit?.touch(touch),
  () => visit?.guest.state && tools.draw(visit.guest, visit.deck),
);

/// Lets a page that is loaded again come back without asking. The browser forgets it when
/// the page is closed.
const memory = {
  read(code) {
    try {
      const it = JSON.parse(sessionStorage.getItem("visit"));
      return it?.code === code ? it : null;
    } catch {
      return null;
    }
  },
  write(it) {
    try {
      if (it) sessionStorage.setItem("visit", JSON.stringify(it));
      else sessionStorage.removeItem("visit");
    } catch {
      // Without it, they ask again.
    }
  },
};

class Visit {
  #lock = null;
  #hand = 0;

  constructor(code, name, pass = null) {
    this.code = code;
    this.guest = new Guest(name, pass);
    this.deck = new Deck();
    this.pieces = new Pieces();
    this.hasNoHost = false;
    this.wire = new Wire(code, {
      connected: () => {
        this.hasNoHost = false;
        this.pieces = new Pieces();
        this.say(this.guest.connected(now()));
      },
      lost: (why) => this.lost(why),
      words: (message) => this.hear(message),
      piece: (data) => {
        const whole = this.pieces.take(data);
        this.wire.got();
        if (!whole) return;
        this.deck.add(whole);
        this.draw();
      },
      way: () => this.draw(),
    });
    this.beat = setInterval(() => {
      this.say(this.guest.tick(now()));
      // The words about waiting come with time alone.
      if (this.guest.waiting(now()) === "long") this.draw();
      else screen.tick(this.guest, this.deck, this.wire, now());
    }, 1000);
    this.draw();
  }

  say(message) {
    if (message) this.wire.say(message);
  }

  hear(message) {
    if (message.t === "slide") {
      this.wire.got();
      this.deck.describe(message);
    } else {
      this.say(this.guest.hear(message, now()));
    }
    if (message.t === "drawn") {
      // It comes many times in a second, and nothing but the slide changes.
      if (this.guest.state) tools.draw(this.guest, this.deck);
      return;
    }
    if (message.t === "welcome") {
      memory.write({ code: this.code, name: this.guest.name, pass: this.guest.pass });
      this.wire.goDirect();
      this.stayAwake();
    }
    this.draw();
  }

  lost(why) {
    this.guest.lost();
    this.hasNoHost = why === Ended.nobody;
    if (why === Ended.over || why === Ended.full) {
      this.guest.hear({ t: "sorry", why: why === Ended.over ? "over" : "full" }, now());
    }
    this.draw();
  }

  /// The hand does something on the slide. The first of it is sent at once.
  touch(touch) {
    this.guest.touch(touch);
    if (!this.#hand) this.#reach();
  }

  #reach() {
    const touches = this.guest.touches();
    for (const touch of touches) this.say(touch);
    this.#hand = touches.length ? setTimeout(() => this.#reach(), PAUSE) : 0;
  }

  act(action) {
    this.say(this.guest.press(action, now()));
    this.draw();
  }

  draw() {
    const { stage, why, state } = this.guest;
    if (stage === "out") {
      const [title, more] = words.out[typeof why === "object" ? "version" : why];
      this.end();
      screen.lobby("wait", title, more, why !== "over" && typeof why !== "object");
    } else if (state) {
      screen.talk(this.guest, this.deck, this.wire, now(), (words) => {
        // The buttons outlive a visit.
        visit?.say(visit.guest.signal(words, now()));
        visit?.draw();
      });
      tools.draw(this.guest, this.deck);
    } else if (this.hasNoHost) {
      screen.lobby("wait", "Nobody presents with this code", "Check the code. If the speaker has only lost the connection, this page goes on by itself.");
    } else if (stage === "door") {
      screen.lobby("wait", "Waiting for the speaker", "They have been asked to let you in.");
    } else {
      screen.lobby("wait", "Connecting", "This can take a few seconds.");
    }
  }

  /// A phone that goes dark in the middle of a talk loses the connection.
  async stayAwake() {
    try {
      this.#lock = await navigator.wakeLock?.request("screen");
    } catch {
      // The browser may refuse, for example to save the battery.
    }
  }

  end() {
    $("grid").close();
    $("numbers").hidePopover();
    clearInterval(this.beat);
    clearTimeout(this.#hand);
    this.wire.end();
    this.#lock?.release();
    this.deck.clear();
    memory.write(null);
    if (visit === this) visit = null;
  }
}

/// Begins with what the address says.
function open() {
  visit?.end();
  const code = readCode(location.hash);
  const before = code && memory.read(code);
  if (before?.pass) {
    visit = new Visit(code, before.name, before.pass);
    return;
  }
  // The code needs no field if the link had it.
  $("code-field").hidden = Boolean(code);
  $("code").value = code ?? "";
  $("join-error").textContent = location.hash && !code ? "The code in this link is not complete." : "";
  screen.lobby("join");
  (code ? $("name") : $("code")).focus();
}

$("join").addEventListener("submit", (event) => {
  event.preventDefault();
  const code = readCode($("code").value);
  const name = $("name").value.trim();
  const error = !code
    ? "The code has twelve letters and digits, such as 7K4M-Q2XP-9TRD."
    : !name && "Enter your name, so that the speaker knows who asks.";
  $("join-error").textContent = error || "";
  if (error) return (code ? $("name") : $("code")).focus();
  if (!globalThis.crypto?.subtle) {
    $("join-error").textContent = "This browser only encrypts on pages with https.";
    return;
  }
  visit = new Visit(code, name);
});

$("again").addEventListener("click", () => {
  const [code, name] = [readCode($("code").value) ?? readCode(location.hash), $("name").value.trim()];
  if (!code || !name) return open();
  visit = new Visit(code, name);
});
$("change").addEventListener("click", () => {
  visit?.end();
  $("code-field").hidden = false;
  $("code").value ||= readCode(location.hash) ?? "";
  screen.lobby("join");
});
$("leave").addEventListener("click", () => {
  if (!visit) return;
  const leaving = visit;
  leaving.say({ t: "leave" });
  leaving.guest.hear({ t: "sorry", why: "left" }, now());
  // The word has to get out first.
  setTimeout(() => leaving.draw(), 150);
});
$("ask").addEventListener("click", () => visit?.say({ t: "ask_for_control" }));
for (const name of ["reading", "guests"]) $(`tab-${name}`).addEventListener("click", () => screen.tab(name));
$("tabs").addEventListener("keydown", ({ key }) => {
  if (key !== "ArrowLeft" && key !== "ArrowRight") return;
  const other = $("reading").hidden ? "reading" : "guests";
  screen.tab(other);
  $(`tab-${other}`).focus();
});

for (const button of document.querySelectorAll("[data-action]")) {
  button.addEventListener("click", () => visit?.act(button.dataset.action));
}
/// Black and white are switches: pressed again, they show the slide.
function toggle(scene) {
  if (visit?.guest.state) visit.act(visit.guest.state.shown.view.scene === scene ? "slide" : scene);
}
for (const id of ["black", "white"]) $(id).addEventListener("click", () => toggle(id));
$("place").addEventListener("click", () => {
  $("grid").showModal();
  screen.grid(visit.guest, visit.deck);
  $("slides").querySelector("[aria-current]")?.focus();
});
$("slides").addEventListener("click", ({ target }) => {
  const button = target.closest("button");
  if (!button) return;
  $("grid").close();
  visit?.act({ go_to: Number(button.dataset.slide) });
});

$("numbers").addEventListener("toggle", () => {
  if (visit?.guest.state) screen.tick(visit.guest, visit.deck, visit.wire, now());
});

const KEYS = {
  ArrowRight: "next",
  ArrowDown: "next",
  PageDown: "next",
  " ": "next",
  ArrowLeft: "back",
  ArrowUp: "back",
  PageUp: "back",
  Home: "first",
  End: "last",
};
addEventListener("keydown", (event) => {
  const { key, target } = event;
  const isElsewhere = $("grid").open || target.closest("input, #tabs, #notes, #guests, #numbers");
  if (!isElsewhere && tools.key(event)) return event.preventDefault();
  if (event.ctrlKey || event.altKey || event.metaKey || !visit?.guest.hasControl) return;
  if (isElsewhere) return;
  if (key === " " && target.closest("button")) return;
  if (key === "b" || key === "w") toggle(key === "b" ? "black" : "white");
  else if (KEYS[key]) visit.act(KEYS[key]);
  else return;
  event.preventDefault();
});

addEventListener("hashchange", open);
addEventListener("online", () => visit?.wire.hurry());
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState !== "visible" || !visit) return;
  visit.wire.hurry();
  if (visit.guest.stage === "in") visit.stayAwake();
});
open();

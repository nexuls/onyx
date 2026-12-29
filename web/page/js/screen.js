// Shows what the guest knows. Nothing here decides anything.
import * as signals from "./signals.js";
import * as words from "./words.js";

const $ = (id) => document.getElementById(id);

function text(id, words) {
  if ($(id).textContent !== words) $(id).textContent = words;
}

function picture(image, url, words) {
  if ((image.getAttribute("src") ?? undefined) === url) return;
  if (url) image.src = url;
  else image.removeAttribute("src");
  image.alt = url ? words : "";
}

export function lobby(stage, title = "", more = "", canAsk = false) {
  document.body.dataset.stage = stage;
  text("wait-title", title);
  text("wait-text", more);
  $("again").hidden = !canAsk;
}

/// Draws the talk as it stands. A signal that is pressed goes to `signal`.
export function talk(guest, deck, wire, now, signal) {
  document.body.dataset.stage = "talk";
  const { shown, host, guests, control, last } = guest.state;
  const { slide, count, scene } = shown.view;
  const isIn = guest.stage === "in";
  const holder = guests.find((it) => it.id === control);

  const now_ = $("now");
  now_.dataset.scene = scene;
  const url = deck.picture(slide);
  picture($("now-picture"), url, `Slide ${slide + 1}`);
  const covered = { black: "The screen is black", white: "The screen is white" }[scene];
  text("now-words", covered ?? (url ? "" : `Slide ${slide + 1} is on its way`));
  const isLast = slide + 1 >= count;
  picture($("next-picture"), isLast ? undefined : deck.picture(slide + 1), `Slide ${slide + 2}`);
  text("next-label", isLast ? "This is the last slide" : "Next");

  const note = deck.note(slide);
  $("notes").toggleAttribute("data-empty", !note);
  if ($("notes").textContent !== (note || "No notes for this slide")) {
    text("notes", note || "No notes for this slide");
    $("notes").scrollTop = 0;
  }
  list(host, guests, control, guest.listed?.id);

  text("place", `${slide + 1} / ${count}`);
  $("place").setAttribute("aria-label", `Slide ${slide + 1} of ${count}. Show all slides`);
  for (const id of ["black", "white"]) $(id).setAttribute("aria-pressed", String(scene === id));
  $("back").disabled = !isIn || slide === 0;
  $("forward").disabled = !isIn || (isLast && scene === "slide");
  for (const id of ["place", "black", "white"]) $(id).disabled = !isIn;
  $("controls").hidden = !holder || holder.id !== guest.listed?.id;
  $("watching").hidden = !$("controls").hidden;
  const isYou = holder && holder.id === guest.listed?.id;
  text("holder", isYou ? "You have control" : `${holder?.name ?? words.speaker(host)} has control`);
  $("holder").toggleAttribute("data-you", Boolean(isYou));
  $("ask").disabled = !isIn || Boolean(guest.listed?.asks);
  text("ask", guest.listed?.asks ? "Asked for control" : "Ask for control");

  // Speakers with an older Onyx have none. Without a connection nobody would say when one is over.
  signals.buttons($("signals"), guest.state.signals ?? [], signal);
  signals.banners($("sent"), isIn ? (guest.state.sent ?? []) : []);

  text("deed", last ? words.deed(last) : "");
  const waits = guest.waiting(now) === "long" ? "Waiting for the speaker’s computer" : "";
  text("message", isIn ? waits || (words.outcome[guest.outcome] ?? "") : "Connection lost. Reconnecting");
  tick(guest, deck, wire, now);
  grid(guest, deck);
}

/// What changes with every second.
export function tick(guest, deck, wire, now) {
  if (!guest.state) return;
  text("time", words.clock(guest.passed(now)));
  text("clock", new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
  for (const button of $("signals").children) button.setAttribute("aria-disabled", String(!guest.canSignal(now)));
  connection(guest, deck, wire, now);
}

/// How good the connection is, and all numbers while they are open.
export function connection(guest, deck, { way, pulse }, now) {
  const quality = way === "none" ? null : pulse.quality(now);
  text("way", words.connection(way, quality));
  $("way").toggleAttribute("data-poor", way === "none" || quality?.grade === "poor");
  if (!$("numbers").matches(":popover-open")) return;
  const all = words.numbers(quality, guest.delay, deck.loaded, guest.state.shown.view.count);
  const lines = all.map(([name, value]) => {
    const [line, what, much] = ["div", "dt", "dd"].map((it) => document.createElement(it));
    what.textContent = name;
    much.textContent = value;
    line.append(what, much);
    return line;
  });
  $("numbers-list").replaceChildren(...lines);
}

/// Everybody as cards, the speaker first, who has control whenever no guest has it.
function list(host, guests, control, you) {
  const speaker = card(words.speaker(host), control === null ? "Has control" : "Presenting", control === null);
  const others = guests.map(({ id, name, presence, asks }) => {
    const has = id === control;
    const state = presence === "away" ? "Not connected" : has ? "Has control" : asks ? "Asks for control" : "Watching";
    return card(id === you ? `${name} (you)` : name, state, has);
  });
  text("tab-guests", `Guests ${guests.length}`);
  $("cards").replaceChildren(speaker, ...others);
}

function card(name, state, hasControl) {
  const [line, who, what] = ["li", "strong", "span"].map((it) => document.createElement(it));
  who.textContent = name;
  who.title = name;
  what.textContent = state;
  line.toggleAttribute("data-control", hasControl);
  line.append(who, what);
  return line;
}

/// All slides, once somebody has opened them.
export function grid(guest, deck) {
  if (!$("grid").open) return;
  if (!guest.hasControl) return $("grid").close();
  const { slide: on, count } = guest.state.shown.view;
  const all = $("slides");
  while (all.children.length > count) all.lastChild.remove();
  while (all.children.length < count) {
    const [line, button] = [document.createElement("li"), document.createElement("button")];
    button.append(document.createElement("img"), String(all.children.length + 1));
    button.dataset.slide = all.children.length;
    line.append(button);
    all.append(line);
  }
  for (const [slide, { firstChild: button }] of [...all.children].entries()) {
    picture(button.firstChild, deck.picture(slide, true), "");
    if (slide === on) button.setAttribute("aria-current", "true");
    else button.removeAttribute("aria-current");
  }
}

/// Shows one of the two tabs beside the slide.
export function tab(name) {
  for (const it of ["reading", "guests"]) {
    $(it).hidden = it !== name;
    $(`tab-${it}`).setAttribute("aria-selected", String(it === name));
    $(`tab-${it}`).tabIndex = it === name ? 0 : -1;
  }
}

// Shows what the guest knows. Nothing here decides anything.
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

/// Draws the talk as it stands.
export function talk(guest, deck, way, now) {
  document.body.dataset.stage = "talk";
  const { shown, guests, control, last } = guest.state;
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
  list(guests, control, guest.listed?.id);

  text("place", `${slide + 1} / ${count}`);
  $("place").setAttribute("aria-label", `Slide ${slide + 1} of ${count}. Show all slides`);
  for (const id of ["black", "white"]) $(id).setAttribute("aria-pressed", String(scene === id));
  $("back").disabled = !isIn || slide === 0;
  $("forward").disabled = !isIn || (isLast && scene === "slide");
  for (const id of ["place", "black", "white"]) $(id).disabled = !isIn;
  $("controls").hidden = !holder || holder.id !== guest.listed?.id;
  $("watching").hidden = !$("controls").hidden;
  text("who", holder ? `${holder.name} has control` : "You are watching");
  $("ask").disabled = !isIn || Boolean(guest.listed?.asks);
  text("ask", guest.listed?.asks ? "Asked for control" : "Ask for control");

  text("deed", last ? words.deed(last) : "");
  const waits = guest.waiting(now) === "long" ? "Waiting for the speaker’s computer" : "";
  text("message", isIn ? waits || (words.outcome[guest.outcome] ?? "") : "Connection lost. Reconnecting");
  const ways = { direct: "Connected directly", meeting: "Connected through the meeting point" };
  text("way", ways[way] ?? "Not connected");
  tick(guest, now);
  grid(guest, deck);
}

/// What changes with every second.
export function tick(guest, now) {
  if (!guest.state) return;
  text("time", words.clock(guest.passed(now)));
  text("clock", new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }));
}

function list(guests, control, you) {
  text("tab-guests", `Guests ${guests.length}`);
  const lines = guests.map(({ id, name, presence, asks }) => {
    const line = document.createElement("li");
    const [who, what] = [document.createElement("span"), document.createElement("span")];
    who.textContent = id === you ? `${name} (you)` : name;
    if (id === control) what.textContent = "Has control";
    else if (presence === "away") what.textContent = "Not connected";
    else if (asks) what.textContent = "Asks for control";
    line.toggleAttribute("data-control", id === control);
    line.append(who, what);
    return line;
  });
  $("guests").replaceChildren(...lines);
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

/// Shows one of the two lists beside the slide.
export function tab(name) {
  for (const it of ["notes", "guests"]) {
    $(it).hidden = it !== name;
    $(`tab-${it}`).setAttribute("aria-selected", String(it === name));
    $(`tab-${it}`).tabIndex = it === name ? 0 : -1;
  }
}

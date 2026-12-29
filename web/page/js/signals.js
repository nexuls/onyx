// Signals: the buttons of the speaker that a guest presses, and what all of them see then.
// The speaker chooses words, icon and colour, and this page only draws what it knows.

/// Drawn by Lucide, like the icons of Onyx, with the ISC licence.
const SHAPES = {
  clock: ["M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20", "M12 6v6l4 2"],
  loud: [
    "M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z",
    "M16 9a5 5 0 0 1 0 6",
    "M19.364 18.364a9 9 0 0 0 0-12.728",
  ],
  question: ["M12 2a10 10 0 1 0 0 20a10 10 0 1 0 0-20", "M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3", "M12 17h.01"],
  hand: [
    "M18 11V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2",
    "M14 10V4a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2",
    "M10 10.5V6a2 2 0 0 0-2-2a2 2 0 0 0-2 2v8",
    "M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
  ],
  pause: ["M15 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z", "M6 3h3a1 1 0 0 1 1 1v16a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1z"],
  slow: [
    "m12 10 2 4v3a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-3a8 8 0 1 0-16 0v3a1 1 0 0 0 1 1h2a1 1 0 0 0 1-1v-3l2-4h4Z",
    "M4.82 7.9 8 10",
    "M15.18 7.9 12 10",
    "M16.93 10H20a2 2 0 0 1 0 4H2",
  ],
  good: [
    "M15 5.88 14 10h5.83a2 2 0 0 1 1.92 2.56l-2.33 8A2 2 0 0 1 17.5 22H4a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2h2.76a2 2 0 0 0 1.79-1.11L12 2a3.13 3.13 0 0 1 3 3.88Z",
    "M7 10v12",
  ],
  bell: [
    "M10.268 21a2 2 0 0 0 3.464 0",
    "M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326",
  ],
};
/// More would cover the slide.
const MOST = 3;

function icon(symbol) {
  const make = (name) => document.createElementNS("http://www.w3.org/2000/svg", name);
  const picture = make("svg");
  picture.setAttribute("viewBox", "0 0 24 24");
  picture.setAttribute("aria-hidden", "true");
  for (const shape of SHAPES[symbol] ?? SHAPES.bell) {
    const path = make("path");
    path.setAttribute("d", shape);
    picture.append(path);
  }
  return picture;
}

/// Draws only what is new, so that a button keeps the focus and nothing is read aloud twice.
function fill(place, all, draw) {
  const now = JSON.stringify(all);
  if (place.dataset.now === now) return;
  place.dataset.now = now;
  place.replaceChildren(...all.map(draw));
}

/// The buttons. Without any, there is no row for them.
export function buttons(place, signals, press) {
  place.hidden = !signals.length;
  fill(place, signals, ({ words, symbol, hue }) => {
    const button = document.createElement("button");
    button.dataset.hue = hue;
    button.append(icon(symbol), words);
    button.addEventListener("click", () => press(words));
    return button;
  });
}

/// What guests tell now, the newest first.
export function banners(place, sent) {
  fill(place, sent.slice(-MOST).reverse(), ({ who, signal }) => {
    const [banner, text, words, name] = ["div", "div", "strong", "span"].map((it) => document.createElement(it));
    banner.dataset.hue = signal.hue;
    words.textContent = signal.words;
    name.textContent = who;
    text.append(words, name);
    banner.append(icon(signal.symbol), text);
    return banner;
  });
}

// Draws what is on a slide: lines, shapes, words and the lasers. It is as large as the picture
// below it, and counts in hundredths of a point like the messages. The other half is
// slices/preview/ui/src/presenting/drawing.rs.
import { svg } from "./icons.js";

export const COLORS = {
  red: "hsl(356 90% 55%)",
  yellow: "hsl(45 100% 50%)",
  green: "hsl(140 75% 40%)",
  blue: "hsl(211 95% 52%)",
  black: "#000",
  white: "#fff",
};
/// Lines are this much higher than their letters.
export const LINE = 1.25;
/// From the upper edge of a line to the foot of its letters, in heights of a letter.
const FOOT = 0.96;
/// Until its size has arrived, a slide is as wide as most of them.
const USUAL = [960, 540];

const color = (tint) => COLORS[tint] ?? COLORS.red;
/// A mark that has not changed is the same object, and keeps its element.
const drawn = new WeakMap();

/// Through the middle between each two places, and round at the places themselves.
export function byHand(points) {
  const [[x, y]] = points;
  let path = `M${x} ${y}`;
  for (let i = 1; i < points.length; i += 1) {
    const [[a, b], [c, d]] = [points[i - 1], points[i]];
    path += `Q${a} ${b} ${(a + c) / 2} ${(b + d) / 2}`;
  }
  const [c, d] = points.at(-1);
  // A line without a length would not be drawn, and a dot is meant.
  return `${path}L${c + 1} ${d}`;
}

/// The line, and the two short ones at its end.
export function arrow([a, b], [c, d], width) {
  const length = Math.min(width * 5, Math.hypot(a - c, b - d) * 0.6);
  const back = Math.atan2(b - d, a - c);
  const end = (turn) => `${c + length * Math.cos(back + turn)} ${d + length * Math.sin(back + turn)}`;
  return `M${a} ${b}L${c} ${d}M${end(0.5)}L${c} ${d}L${end(-0.5)}`;
}

function shape({ figure, from, to, width }) {
  const [[a, b], [c, d]] = [from, to];
  if (figure === "arrow") return svg("path", { d: arrow(from, to, width) });
  if (figure === "rectangle") return svg("path", { d: `M${a} ${b}H${c}V${d}H${a}Z` });
  if (figure !== "ellipse") return svg("path", { d: `M${a} ${b}L${c} ${d}` });
  const [rx, ry] = [Math.abs(c - a) / 2, Math.abs(d - b) / 2];
  return svg("ellipse", { cx: (a + c) / 2, cy: (b + d) / 2, rx, ry });
}

function element(mark) {
  if (mark.t === "text") {
    const { at, words, tint, height, length } = mark;
    const text = svg("text", { x: at[0], y: at[1] + height * FOOT, "font-size": height, fill: color(tint) });
    // As long as for the audience, whatever letters there are on this device.
    if (length) text.setAttribute("textLength", length);
    text.setAttribute("lengthAdjust", "spacingAndGlyphs");
    text.textContent = words;
    return text;
  }
  const line = mark.t === "stroke" ? svg("path", { d: byHand(mark.points) }) : shape(mark);
  line.setAttribute("stroke", color(mark.tint));
  line.setAttribute("stroke-width", mark.width);
  return line;
}

export class Ink {
  #paper;
  #marks = svg("g");
  #lasers = ["speaker", "guest"].map((whose) => svg("circle", { class: "laser", "data-whose": whose }));

  /// `place` is an empty svg above the picture.
  constructor(place) {
    this.place = place;
    // What is written over the edge of the slide is not seen there either.
    this.#paper = svg("svg");
    this.#paper.append(this.#marks, ...this.#lasers);
    place.append(this.#paper);
  }

  /// The size of the slide in hundredths of a point.
  size = USUAL;

  draw(board, slide, size = USUAL, hidden = null) {
    const [width, height] = size.map((it) => Math.round(it * 100));
    if (this.size[0] !== width || this.size[1] !== height) {
      this.size = [width, height];
      this.place.setAttribute("viewBox", `0 0 ${width} ${height}`);
      this.#paper.setAttribute("width", width);
      this.#paper.setAttribute("height", height);
    }
    const all = (board?.on(slide) ?? []).filter((mark) => mark !== hidden);
    const now = all.map((mark) => {
      if (!drawn.has(mark)) drawn.set(mark, element(mark));
      return drawn.get(mark);
    });
    const before = this.#marks.childNodes;
    if (now.length !== before.length || now.some((it, i) => it !== before[i])) this.#marks.replaceChildren(...now);
    const dots = board?.dots?.slide === slide ? board.dots : {};
    for (const laser of this.#lasers) {
      const at = dots[laser.dataset.whose];
      laser.toggleAttribute("data-on", Boolean(at));
      laser.setAttribute("r", height * 0.0055);
      if (at) laser.style.transform = `translate(${at[0]}px, ${at[1]}px)`;
    }
  }

  /// Where the pointer is on the slide, and whether it is on it at all.
  locate({ clientX, clientY }) {
    const { x, y } = new DOMPoint(clientX, clientY).matrixTransform(this.#paper.getScreenCTM().inverse());
    const at = [x, y].map((it, i) => Math.round(Math.min(Math.max(it, 0), this.size[i])));
    return { at, isOn: x >= 0 && y >= 0 && x <= this.size[0] && y <= this.size[1] };
  }

  /// So many pixels on the screen are one hundredth of a point.
  get scale() {
    return this.#paper.getScreenCTM().a;
  }
}

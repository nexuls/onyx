// The slides that have arrived. Pictures stay packed until they are shown.

/// What the host may send. Nothing here says which one, so the first bytes do.
function kindOf(parts) {
  const [first, second] = parts[0];
  if (first === 0xff && second === 0xd8) return "image/jpeg";
  if (first === 0x89 && second === 0x50) return "image/png";
  return first === 0x52 && second === 0x49 ? "image/webp" : null;
}

/// No talk has more, and room is made for all of them.
export const MOST_SLIDES = 10_000;

export class Deck {
  number = 0;
  #slides = new Map();

  #slide(deck, slide) {
    if (deck < this.number || !(slide >= 0 && slide < MOST_SLIDES)) return null;
    if (deck > this.number) this.clear(deck);
    if (!this.#slides.has(slide)) this.#slides.set(slide, {});
    return this.#slides.get(slide);
  }

  /// Begins again, since the file has changed.
  clear(deck = 0) {
    for (const { small, full } of this.#slides.values()) {
      for (const url of [small, full]) if (url) URL.revokeObjectURL(url);
    }
    this.#slides.clear();
    this.number = deck;
  }

  describe({ deck, slide, size, note }) {
    const place = this.#slide(deck, slide);
    // Everything is measured with it.
    const isSize = Array.isArray(size) && size.length === 2 && size.every((it) => it >= 1 && it <= 100_000);
    if (place) Object.assign(place, { size: isSize ? size : undefined, note });
  }

  /// Width and height in points, or undefined until they have arrived.
  size(slide) {
    return this.#slides.get(slide)?.size;
  }

  add({ deck, slide, small, parts }) {
    const type = kindOf(parts);
    const place = type && this.#slide(deck, slide);
    if (!place) return;
    const key = small ? "small" : "full";
    if (place[key]) URL.revokeObjectURL(place[key]);
    place[key] = URL.createObjectURL(new Blob(parts, { type }));
  }

  /// The best picture there is, or undefined.
  picture(slide, wantsSmall = false) {
    const { small, full } = this.#slides.get(slide) ?? {};
    return wantsSmall ? (small ?? full) : (full ?? small);
  }

  /// How many slides can be shown as they are meant to be.
  get loaded() {
    return [...this.#slides.values()].filter((it) => it.full).length;
  }

  /// `undefined` until it has arrived, and null if there is none.
  note(slide) {
    return this.#slides.get(slide)?.note;
  }
}

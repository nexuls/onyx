// What is drawn on the slides, as the speaker's computer tells it, and what the hand of the
// guest does. The hand draws nothing here: a line appears when the audience has it. The other
// halves are board.rs and guest/drawing.rs in slices/guests/logic/src.

/// Places that are told at once.
const MOST = 64;
/// Nobody draws more on a slide.
const MOST_MARKS = 20_000;

export class Board {
  #slides = new Map();
  /// Where the lasers point: { slide, speaker, guest }.
  dots = null;

  /// The marks on a slide, the lowest first. One that has changed is another object.
  on(slide) {
    return this.#slides.get(slide) ?? [];
  }

  /// false if the change makes no sense here.
  take(change) {
    if (change.dots) {
      this.dots = change.dots;
      return true;
    }
    const { slide, at, gone, marks, points } = change.marks ?? change.grow ?? {};
    if (!Number.isInteger(at) || at < 0) return false;
    const now = [...this.on(slide)];
    if (marks) {
      if (at + gone > now.length || now.length + marks.length > MOST_MARKS) return false;
      now.splice(at, gone, ...marks);
    } else {
      if (now[at]?.t !== "stroke") return false;
      now[at] = { ...now[at], points: now[at].points.concat(points) };
    }
    this.#slides.set(slide, now);
    return true;
  }
}

/// What the hand has done and was not sent yet.
export class Touches {
  #later = [];
  #count = 0;

  /// `seen` is the number of what they saw when they did it.
  add(touch, seen) {
    const last = this.#later.at(-1);
    if (last?.seen === seen) {
      if (isPoint(last.touch) && isPoint(touch)) {
        last.touch = touch;
        return;
      }
      const [before, more] = [last.touch.pull, touch.pull];
      if (before && more && before.even === more.even && before.to.length + more.to.length <= MOST) {
        before.to.push(...more.to);
        return;
      }
    }
    this.#later.push({ seen, touch });
  }

  /// Everything as messages. Each has a number that grows, so that none is done twice.
  take() {
    return this.#later.splice(0).map((it) => ({ t: "touch", number: (this.#count += 1), ...it }));
  }

  clear() {
    this.#later = [];
  }
}

const isPoint = (touch) => touch.point !== undefined;

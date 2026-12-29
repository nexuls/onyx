// Measures the connection to the host. The other half is slices/guests/logic, in
// wire/pulse.rs and quality.rs, with the same limits. Times are in milliseconds.

/// Between two questions. Through the meeting point it is less often, since that costs somebody.
const EVERY = { direct: 2_000, meeting: 4_000 };
/// An answer that takes longer is lost.
const LATE = 3_000;
const MOST = 30;
/// The latency is the middle one of so many, so that one slow answer does not move it.
const RECENT = 5;
/// Up to there it is good, and up to there fair: latency, jitter, and lost of a hundred.
const GRADES = [
  ["good", 150, 50, 4],
  ["fair", 400, 150, 12],
];

export class Pulse {
  #way = "meeting";
  #number = 0;
  #questions = [];
  #asked = -Infinity;
  #latency = null;
  #bytes = [0, 0];
  #since = 0;
  #speed = [0, 0];

  /// Another way was taken, so nothing that was measured holds.
  begin(way, now) {
    this.#way = way;
    this.#questions = [];
    this.#asked = -Infinity;
    this.#latency = null;
    this.#bytes = [0, 0];
    this.#since = now;
    this.#speed = [0, 0];
  }

  /// Gives the number of the next question once it is due, and null before.
  ask(now) {
    // Timers come a little early or late.
    if (now - this.#asked < EVERY[this.#way] - 100) return null;
    this.#asked = now;
    const seconds = Math.max(now - this.#since, 1) / 1000;
    this.#speed = this.#bytes.map((it) => it / seconds);
    this.#bytes = [0, 0];
    this.#since = now;
    this.#number += 1;
    this.#questions.push({ number: this.#number, asked: now, took: null });
    if (this.#questions.length > MOST) this.#questions.shift();
    return this.#number;
  }

  answered(number, now) {
    const question = this.#questions.find((it) => it.number === number && it.took === null);
    if (!question) return;
    question.took = now - question.asked;
    const recent = this.#times().slice(-RECENT).sort((one, other) => one - other);
    this.#latency = recent[Math.floor(recent.length / 2)];
  }

  sent(bytes) {
    this.#bytes[0] += bytes;
  }

  got(bytes) {
    this.#bytes[1] += bytes;
  }

  #times() {
    return this.#questions.map((it) => it.took).filter((it) => it !== null);
  }

  /// null until the first answer. `loss` is null through the meeting point, where nothing is
  /// lost and only comes later.
  quality(now) {
    if (this.#latency === null) return null;
    const times = this.#times();
    const steps = times.slice(1).map((it, at) => Math.abs(it - times[at]));
    const jitter = steps.reduce((all, it) => all + it, 0) / Math.max(steps.length, 1);
    const lost = this.#questions.filter((it) => it.took === null && now - it.asked >= LATE).length;
    const of = lost + times.length;
    const loss = this.#way === "direct" && of > 0 ? { lost, of } : null;
    const percent = loss ? Math.round((lost * 100) / of) : 0;
    const is = ([, latency, varies, most]) => this.#latency <= latency && jitter <= varies && percent <= most;
    return {
      way: this.#way,
      grade: GRADES.find(is)?.[0] ?? "poor",
      latency: this.#latency,
      jitter,
      loss,
      percent,
      up: this.#speed[0],
      down: this.#speed[1],
    };
  }
}

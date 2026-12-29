// The guest: what they may do, and what they are told. It has no way to change the slide,
// since only the host does that. The other half, with tests for bad networks, is
// slices/guests/logic/src/guest.rs. Times are in milliseconds.

const VERSION = 1;
/// An answer that takes longer was lost, or its question was.
const AGAIN = 2000;
/// Waiting is worth words after that.
const LONG = 1000;
/// The host takes no signals that follow each other sooner.
const REST = 4000;

export class Guest {
  /// "knocking", "door", "in", "returning" or "out".
  stage = "knocking";
  /// Why they are out.
  why = null;
  state = null;
  stateAt = 0;
  outcome = null;
  /// From pressing until the audience had the slide, the last time. null before.
  delay = null;
  #act = null;
  #acts = 0;
  #pass = null;
  #you = null;
  #saidAt = 0;
  #signalledAt = -Infinity;

  /// With a pass from before, they come back without being asked for.
  constructor(name, pass = null) {
    this.name = name;
    this.#pass = pass;
    if (pass) this.stage = "returning";
  }

  get pass() {
    return this.#pass;
  }

  get hasControl() {
    return this.stage === "in" && this.state !== null && this.state.control === this.#you;
  }

  /// Their own line in the list.
  get listed() {
    return this.state?.guests.find((it) => it.id === this.#you);
  }

  #hello(now) {
    this.#saidAt = now;
    return this.#pass
      ? { t: "return", version: VERSION, pass: this.#pass }
      : { t: "join", version: VERSION, name: this.name };
  }

  /// There is a new connection. Gives what has to be sent.
  connected(now) {
    return this.stage === "out" ? null : this.#hello(now);
  }

  lost() {
    if (this.stage === "in") this.stage = "returning";
    if (this.stage === "door") this.stage = "knocking";
  }

  /// The host has said something. Gives the answer, if there is one.
  hear(message, now) {
    switch (message.t) {
      case "wait":
        if (this.stage === "knocking") this.stage = "door";
        break;
      case "welcome":
        if (this.stage === "out") break;
        if (this.#you !== message.you) {
          this.state = null;
          this.#act = null;
        }
        this.#you = message.you;
        this.#pass = message.pass;
        this.#acts = Math.max(this.#acts, message.acts);
        this.stage = "in";
        break;
      case "sorry":
        if (message.why === "unknown") {
          if (!this.#pass) break;
          this.#pass = null;
          this.stage = "knocking";
          return this.#hello(now);
        }
        this.stage = "out";
        this.why = message.why;
        break;
      case "state":
        if (this.stage === "in" && (!this.state || message.number > this.state.number)) {
          this.state = message;
          this.stateAt = now;
        }
        break;
      case "answer":
        if (this.#act?.number === message.number) {
          if (["done", "not_drawn"].includes(message.outcome)) this.delay = now - this.#act.since;
          this.#act = null;
          this.outcome = message.outcome;
        }
        break;
      default:
    }
    return null;
  }

  /// A button was pressed. Gives what has to be sent. Nothing without control, and while the
  /// last one has no answer, so that a quick hand skips no slide.
  press(action, now) {
    if (!this.hasControl || this.#act) return null;
    this.#acts += 1;
    const act = { t: "act", number: this.#acts, seen: this.state.shown.number, action };
    this.#act = { ...act, message: act, since: now };
    this.outcome = null;
    this.#saidAt = now;
    return act;
  }

  canSignal(now) {
    return this.stage === "in" && now - this.#signalledAt >= REST;
  }

  /// Tells the speaker something, which needs no control. Gives what has to be sent. It is not
  /// sent again if it gets lost: too late, it would only confuse.
  signal(words, now) {
    if (!this.canSignal(now)) return null;
    this.#signalledAt = now;
    return { t: "signal", words };
  }

  /// "no", "yes" or "long".
  waiting(now) {
    if (!this.#act) return "no";
    return now - this.#act.since < LONG ? "yes" : "long";
  }

  /// Has to be called about once in a second. Gives what has to be sent again.
  tick(now) {
    if (now - this.#saidAt < AGAIN || this.stage === "out") return null;
    if (this.stage !== "in") return this.#hello(now);
    if (!this.#act) return null;
    this.#saidAt = now;
    return this.#act.message;
  }

  /// How long the talk goes on already.
  passed(now) {
    if (!this.state) return 0;
    const { passed, is_running: isRunning } = this.state.time;
    return passed + (isRunning ? now - this.stateAt : 0);
  }
}

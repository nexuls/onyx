// The connection to the host: first through the meeting point, then directly if the networks
// allow it. If it breaks, all of it is made again. The other half is
// slices/guests/logic/src/wire.
import { Kind, read, write } from "./frame.js";
import { greet, keysOf } from "./secret.js";

const SERVERS = [{ urls: "stun:stun.cloudflare.com:3478" }, { urls: "stun:stun.l.google.com:19302" }];
/// The host answers a ping, so it is gone after that.
const SILENCE = 12_000;
const PING = 4_000;
/// Until our addresses are known. What is found later is left out.
const LOOK = 2_000;
/// The meeting point is left when the direct way has held for that long.
const LEAVE = 5_000;
const LONGEST_PAUSE = 10_000;
/// A direct way that breaks before that was not good. After two of them we stay with the
/// meeting point, or the guest would come and go for ever.
const HOLDS = 30_000;
const TRIES = 2;

/// Why the meeting point has ended a connection, from web/meeting/worker.js.
export const Ended = { over: 4000, sentAway: 4001, nobody: 4004, full: 4029 };

export class Wire {
  /// "none", "meeting" or "direct".
  way = "none";
  #to;
  #keys = null;
  #link = null;
  #pause = 1_000;
  #timer = 0;
  #isOver = false;
  #broken = 0;
  #direct = 0;

  /// `to` has `connected()`, `lost(why)`, `words(message)`, `piece(data)` and `way()`.
  constructor(code, to) {
    this.#to = to;
    this.#keys = keysOf(code);
    this.#connect();
    this.beat = setInterval(() => this.#link?.tick(performance.now()), 1_000);
  }

  async #connect() {
    clearTimeout(this.#timer);
    this.#timer = 0;
    const keys = await this.#keys;
    if (this.#isOver || this.#link) return;
    this.#link = new Link(keys, {
      ...this.#to,
      connected: () => {
        this.#pause = 1_000;
        this.#go("meeting");
        this.#to.connected();
      },
      direct: () => {
        this.#direct = performance.now();
        this.#go("direct");
      },
      lost: (why) => {
        this.#link = null;
        if (this.way === "direct" && performance.now() - this.#direct < HOLDS) this.#broken += 1;
        this.way = "none";
        if (this.#isOver) return;
        this.#timer = setTimeout(() => this.#connect(), this.#pause);
        this.#pause = Math.min(this.#pause * 2, LONGEST_PAUSE);
        this.#to.lost(why);
      },
    });
  }

  #go(way) {
    this.way = way;
    this.#to.way();
  }

  /// The network is back, or somebody looks at the page again.
  hurry() {
    if (this.#timer) this.#connect();
  }

  say(message) {
    this.#link?.send(Kind.words, JSON.stringify(message));
  }

  /// So many pieces and descriptions of slides have arrived on this connection.
  got() {
    this.#link?.got();
  }

  /// Tries to go without the meeting point between.
  goDirect() {
    if (this.#broken < TRIES) this.#link?.goDirect();
  }

  end() {
    this.#isOver = true;
    clearTimeout(this.#timer);
    clearInterval(this.beat);
    this.#link?.end();
  }
}

/// One connection, from the first word to the last.
class Link {
  #to;
  #socket;
  #greeting = null;
  #seal = null;
  /// What is sealed has to be sent in that order, and sealing takes a moment each time.
  #out = Promise.resolve();
  #in = Promise.resolve();
  #peer = null;
  #words = null;
  #heard = performance.now();
  #pinged = 0;
  #got = 0;
  #isEnded = false;

  constructor(keys, to) {
    this.#to = to;
    const address = new URL(`/guest?room=${keys.room}`, location.href);
    address.protocol = address.protocol === "https:" ? "wss:" : "ws:";
    this.#socket = new WebSocket(address);
    this.#socket.binaryType = "arraybuffer";
    this.#socket.onopen = async () => {
      this.#greeting = await greet();
      this.#socket.send(this.#greeting.ours);
    };
    this.#socket.onmessage = ({ data }) => {
      this.#in = this.#in.then(() => this.#receive(new Uint8Array(data), keys)).catch(() => this.end());
    };
    this.#socket.onclose = ({ code }) => {
      // What came before has to be heard first: it may say why.
      this.#in.then(() => {
        // Only the host sends somebody away, and then the direct way has ended as well.
        if (!this.#words || code === Ended.sentAway) this.end(code);
      });
    };
  }

  async #receive(data, keys) {
    if (!this.#seal) {
      this.#seal = await this.#greeting.agree(data, keys.door);
      this.#heard = performance.now();
      this.#to.connected();
      return;
    }
    this.#hear(new Uint8Array(await this.#seal.opener.open(data)));
  }

  #hear(data) {
    if (this.#isEnded) return;
    this.#heard = performance.now();
    const frame = read(data);
    switch (frame?.kind) {
      case Kind.words:
        this.#to.words(JSON.parse(frame.text));
        break;
      case Kind.piece:
        this.#to.piece(frame.data);
        break;
      case Kind.signal:
        this.#peer?.setRemoteDescription({ type: "answer", sdp: frame.text }).catch(() => {});
        break;
      case Kind.ping:
        this.send(Kind.pong, frame.number);
        break;
      default:
    }
  }

  send(kind, content) {
    const data = write(kind, content);
    if (this.#words) {
      if (this.#words.readyState === "open") this.#words.send(data);
      return;
    }
    if (!this.#seal) return;
    this.#out = this.#out
      .then(() => this.#seal.sealer.seal(data))
      .then((sealed) => this.#socket.readyState === WebSocket.OPEN && this.#socket.send(sealed))
      .catch(() => this.end());
  }

  got() {
    this.#got += 1;
    this.send(Kind.got, this.#got);
  }

  tick(now) {
    if (now - this.#heard > SILENCE) return this.end();
    if (now - this.#pinged < PING) return;
    this.#pinged = now;
    this.send(Kind.ping, 0);
  }

  async goDirect() {
    if (this.#peer || !globalThis.RTCPeerConnection) return;
    const peer = new RTCPeerConnection({ iceServers: SERVERS });
    this.#peer = peer;
    const channels = ["words", "pictures"].map((name) => peer.createDataChannel(name));
    const opened = channels.map(
      (channel) =>
        new Promise((open) => {
          channel.binaryType = "arraybuffer";
          channel.onopen = open;
          channel.onmessage = ({ data }) => this.#hear(new Uint8Array(data));
        }),
    );
    try {
      await peer.setLocalDescription(await peer.createOffer());
      await Promise.race([
        new Promise((done) => {
          peer.onicegatheringstatechange = () => peer.iceGatheringState === "complete" && done();
        }),
        new Promise((done) => setTimeout(done, LOOK)),
      ]);
      if (this.#isEnded) return;
      this.send(Kind.signal, peer.localDescription.sdp);
    } catch {
      // The meeting point goes on.
      return;
    }
    await Promise.all(opened);
    if (this.#isEnded) return;
    // What is being sealed still goes the old way, and may arrive later. The numbers in the
    // messages take care of that.
    this.#words = channels[0];
    peer.onconnectionstatechange = () => {
      if (["failed", "closed"].includes(peer.connectionState)) this.end();
    };
    for (const channel of channels) channel.onclose = () => this.end();
    // The host learns of the new way with the first word on it.
    this.send(Kind.ping, 0);
    this.#to.direct();
    setTimeout(() => this.#socket.close(), LEAVE);
  }

  end(why) {
    if (this.#isEnded) return;
    this.#isEnded = true;
    this.#socket.close();
    this.#peer?.close();
    this.#to.lost(why);
  }
}

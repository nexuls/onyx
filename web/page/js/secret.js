// What keeps the talk secret from the meeting point. The other half, with the reasons, is
// slices/guests/logic/src/secret.rs. Both have the same example in their tests.

const bytes = (text) => new TextEncoder().encode(text);
const subtle = globalThis.crypto?.subtle;

const LETTERS = /^[2-9A-HJ-NP-Z]{12}$/;

/// The code in what was typed or pasted, or null.
export function readCode(typed) {
  const code = typed.split("#").pop().replace(/[\s-]/g, "").toUpperCase();
  return LETTERS.test(code) ? code : null;
}

async function mix(secret, salt) {
  const key = await subtle.importKey("raw", secret, "HKDF", false, ["deriveBits"]);
  return async (purpose, length) => {
    const how = { name: "HKDF", hash: "SHA-256", salt, info: bytes(purpose) };
    return new Uint8Array(await subtle.deriveBits(how, key, length * 8));
  };
}

/// The name of the room, and the key that opens the door.
export async function keysOf(code) {
  const key = await subtle.importKey("raw", bytes(code), "PBKDF2", false, ["deriveBits"]);
  const salt = bytes("onyx talk version 1");
  const how = { name: "PBKDF2", hash: "SHA-256", salt, iterations: 600_000 };
  const expand = await mix(await subtle.deriveBits(how, key, 256), new Uint8Array());
  const room = await expand("room", 16);
  const hex = Array.from(room, (it) => it.toString(16).padStart(2, "0")).join("");
  return { room: hex, door: await expand("door", 32) };
}

/// One direction. The count is part of each message, so that none can be left out.
class Counted {
  constructor(key) {
    this.key = key;
    this.count = 0n;
  }

  how() {
    const iv = new Uint8Array(12);
    new DataView(iv.buffer).setBigUint64(4, this.count++);
    return { name: "AES-GCM", iv };
  }

  seal(data) {
    return subtle.encrypt(this.how(), this.key, data);
  }

  open(data) {
    return subtle.decrypt(this.how(), this.key, data);
  }
}

/// Half of a connection. `ours` goes to the host in the open.
export async function greet() {
  const curve = { name: "ECDH", namedCurve: "P-256" };
  const pair = await subtle.generateKey(curve, false, ["deriveBits"]);
  const ours = new Uint8Array(await subtle.exportKey("raw", pair.publicKey));
  const agree = async (theirs, door) => {
    const host = await subtle.importKey("raw", theirs, curve, false, []);
    const how = { name: "ECDH", public: host };
    const shared = new Uint8Array(await subtle.deriveBits(how, pair.privateKey, 256));
    const expand = await mix(join(shared, door), join(ours, theirs));
    const key = async (purpose, use) =>
      new Counted(await subtle.importKey("raw", await expand(purpose, 32), "AES-GCM", false, [use]));
    return { sealer: await key("guest", "encrypt"), opener: await key("host", "decrypt") };
  };
  return { ours, agree };
}

export function join(first, second) {
  const all = new Uint8Array(first.length + second.length);
  all.set(first);
  all.set(second, first.length);
  return all;
}

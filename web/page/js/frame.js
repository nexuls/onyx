// What is sent at once, and how pictures are put together again. The other half is
// foundation/talk, in frame.rs and piece.rs.

export const Kind = { words: 0, piece: 1, signal: 2, ping: 3, pong: 4, got: 5 };

const HEAD = 13;
const LONGEST = 16 * 1024 - HEAD;
/// Pictures of which parts are missing. The host never begins more.
const OPEN = 8;
const MOST_PARTS = 128;

export function write(kind, content) {
  let rest = content;
  if (typeof content === "string") rest = new TextEncoder().encode(content);
  if (typeof content === "number") {
    rest = new Uint8Array(4);
    new DataView(rest.buffer).setUint32(0, content);
  }
  const all = new Uint8Array(1 + rest.length);
  all[0] = kind;
  all.set(rest, 1);
  return all;
}

/// Reads a frame, or gives null.
export function read(data) {
  const kind = data[0];
  const rest = data.subarray(1);
  switch (kind) {
    case Kind.words:
    case Kind.signal:
      return { kind, text: new TextDecoder().decode(rest) };
    case Kind.piece:
      return { kind, data: rest };
    case Kind.ping:
    case Kind.pong:
      if (rest.length !== 4) return null;
      return { kind, number: new DataView(rest.buffer, rest.byteOffset).getUint32(0) };
    default:
      return null;
  }
}

/// Puts pictures together.
export class Pieces {
  open = new Map();

  /// Takes a part, and gives the picture if it was the last one missing.
  take(data) {
    if (data.length <= HEAD) return null;
    const head = new DataView(data.buffer, data.byteOffset);
    const small = data[0] === 0;
    const [deck, slide] = [head.getUint32(1), head.getUint32(5)];
    const [part, parts] = [head.getUint16(9), head.getUint16(11)];
    if (part >= parts || parts > MOST_PARTS || data.length > HEAD + LONGEST) return null;
    const key = `${deck} ${slide} ${small}`;
    for (const [other, it] of this.open) if (it.deck < deck) this.open.delete(other);
    let picture = this.open.get(key);
    if (picture?.parts.length !== parts) {
      picture = { deck, parts: new Array(parts).fill(null), missing: parts };
      if (this.open.size >= OPEN) this.open.delete(this.open.keys().next().value);
      this.open.set(key, picture);
    }
    if (!picture.parts[part]) picture.missing -= 1;
    picture.parts[part] = data.slice(HEAD);
    if (picture.missing > 0) return null;
    this.open.delete(key);
    return { deck, slide, small, parts: picture.parts };
  }
}

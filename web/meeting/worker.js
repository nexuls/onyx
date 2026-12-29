// The meeting point of a talk: passes messages between the host and the guests.
//
// It cannot read them, since they are sealed with a key that it never gets, and it keeps
// nothing but the proof of the host. What it can see is who speaks when, and how much.
//
// Each message between here and the host begins with the number of a guest, in 4 bytes. If
// nothing follows, that guest is gone, or is to be sent away. The number 0 ends the talk.
import { DurableObject } from "cloudflare:workers";

const LONGEST = 64 * 1024 + 256;
/// All who are in, who wait at the door, and some who come and go.
const MOST_GUESTS = 50;
/// So long a room waits for its host to come back.
const PATIENCE = 10 * 60 * 1000;
/// Messages of one guest in ten seconds. Those with pictures answer each second one.
const MOST_MESSAGES = 3000;

// Why a connection has ended. The page knows them as well.
const OVER = 4000;
const SENT_AWAY = 4001;
const NOBODY = 4004;
const FULL = 4029;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const room = url.searchParams.get("room") ?? "";
    const isDoor = url.pathname === "/host" || url.pathname === "/guest";
    if (!isDoor || !/^[0-9a-f]{32}$/.test(room)) return new Response("Not found", { status: 404 });
    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("Only for web sockets", { status: 426 });
    }
    const key = request.headers.get("CF-Connecting-IP") ?? "";
    const { success } = await env.ATTEMPTS.limit({ key });
    if (!success) return new Response("Too many attempts", { status: 429 });
    return env.ROOMS.get(env.ROOMS.idFromName(room)).fetch(request);
  },
};

export class Room extends DurableObject {
  /// Messages of each guest, forgotten when the room sleeps, which it does not in a flood.
  counts = new Map();

  async fetch(request) {
    const isHost = new URL(request.url).pathname === "/host";
    if (isHost) {
      const proof = request.headers.get("Onyx-Proof") ?? "";
      if (!/^[0-9a-f]{64}$/.test(proof)) return new Response("No proof", { status: 400 });
      // Guests know the code as well, but only the first host has this.
      const known = await this.ctx.storage.get("proof");
      if (known && known !== proof) return new Response("There is a host", { status: 403 });
      if (!known) await this.ctx.storage.put("proof", proof);
      await this.ctx.storage.deleteAlarm();
    }
    const [theirs, ours] = Object.values(new WebSocketPair());
    const answer = new Response(null, { status: 101, webSocket: theirs });
    if (isHost) {
      // It has lost the last connection, and with it all guests that came through it.
      this.empty(SENT_AWAY);
      this.ctx.acceptWebSocket(ours, ["host"]);
      ours.serializeAttachment(0);
      return answer;
    }
    // A page cannot read why it was refused, only why a connection has ended.
    const why = !this.host() ? NOBODY : this.ctx.getWebSockets("guest").length >= MOST_GUESTS ? FULL : 0;
    if (why) {
      ours.accept();
      ours.close(why);
      return answer;
    }
    const id = crypto.getRandomValues(new Uint32Array(1))[0] || 1;
    this.ctx.acceptWebSocket(ours, ["guest", String(id)]);
    ours.serializeAttachment(id);
    return answer;
  }

  host() {
    return this.ctx.getWebSockets("host").find((it) => it.readyState === WebSocket.OPEN);
  }

  webSocketMessage(socket, message) {
    const id = socket.deserializeAttachment();
    if (typeof message === "string" || message.byteLength > LONGEST) return socket.close(1009);
    if (id === 0) return this.fromHost(message);
    // Nothing would mean that they are gone.
    if (message.byteLength === 0) return;
    if (this.isFlood(id)) return this.leave(socket, id, SENT_AWAY);
    this.tellHost(id, new Uint8Array(message));
  }

  async fromHost(message) {
    if (message.byteLength < 4) return;
    const id = new DataView(message).getUint32(0);
    if (id === 0) {
      this.empty(OVER);
      await this.ctx.storage.deleteAlarm();
      await this.ctx.storage.deleteAll();
      return;
    }
    const guest = this.ctx.getWebSockets(String(id)).find((it) => it.readyState === WebSocket.OPEN);
    if (message.byteLength === 4) guest?.close(SENT_AWAY);
    else guest?.send(message.slice(4));
  }

  tellHost(id, message) {
    const all = new Uint8Array(4 + message.byteLength);
    new DataView(all.buffer).setUint32(0, id);
    all.set(message, 4);
    this.host()?.send(all);
  }

  isFlood(id) {
    const now = Date.now();
    const last = this.counts.get(id);
    const count = last && now - last.since < 10_000 ? last : { since: now, messages: 0 };
    count.messages += 1;
    this.counts.set(id, count);
    return count.messages > MOST_MESSAGES;
  }

  leave(socket, id, why) {
    socket.close(why);
    this.counts.delete(id);
    this.tellHost(id, new Uint8Array());
  }

  /// Ends all connections.
  empty(why) {
    this.counts.clear();
    for (const socket of this.ctx.getWebSockets()) socket.close(why);
  }

  async webSocketClose(socket) {
    const id = socket.deserializeAttachment();
    if (id !== 0) {
      this.counts.delete(id);
      this.tellHost(id, new Uint8Array());
      return;
    }
    // An old connection of a host who is back already is no loss.
    if (this.host()) return;
    this.empty(NOBODY);
    if (await this.ctx.storage.get("proof")) await this.ctx.storage.setAlarm(Date.now() + PATIENCE);
  }

  webSocketError(socket) {
    return this.webSocketClose(socket);
  }

  /// The host has not come back.
  async alarm() {
    await this.ctx.storage.deleteAll();
  }
}

# 0023: Guests need nothing but what browsers have built in

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

A [guest](../plans/m11-guests.md) uses a browser or Onyx, and both have to speak the same way. The meeting point passes messages on and must not read them. The plan wanted Argon2id for the code, and `foundation/talk` as WebAssembly in the page. Browsers have no Argon2id, so both would need a build with more tools and a page that few can check.

## Decision

- **The page is plain JavaScript** without a build and without libraries. The Worker serves it. So the meeting point and the page have one address, and one setting.
- **The code becomes keys** with PBKDF2-SHA256, 600,000 rounds, and HKDF: the name of the room, and a key for the door.
- **Each connection has keys of its own:** ECDH on P-256 when it begins, mixed with the key of the door, then AES-256-GCM with one key for each direction and counted nonces.
- **The same encryption is used on the direct way,** inside that of WebRTC. The address of the direct way is agreed on through the encrypted line, so the meeting point cannot put itself in between.
- **`https://onyx.nexul.in` is built in,** as the user wished (2026-12-29). It comes from `app/onyx/.env` when Onyx is built. A setting names another one, since anybody can run their own for free.

## Consequences

- The host uses aws-lc-rs, which is there for WebRTC already. The guest uses WebCrypto.
- A code has 60 random bits. PBKDF2 slows down guessing less than Argon2id, but with that many bits guessing is hopeless either way: the code is made by Onyx, not by people.
- **Whoever runs the meeting point also serves the page,** so they could serve one that betrays the guest. A guest in Onyx has no such page. Whoever does not want to trust ours can run their own.
- **All users share the free plan** of that one meeting point. Its limits are in the [plan](../plans/m11-guests.md#free-and-its-limits).
- The protocol is written twice, in Rust and in JavaScript. Fixed examples are tested on both sides.

## Alternatives

- **Argon2id as WebAssembly:** a build step and 50 KB for no real gain, see above.
- **A password exchange such as SPAKE2:** right for short codes. Ours are long.
- **Only the encryption of TLS:** Cloudflare would see slides and notes.

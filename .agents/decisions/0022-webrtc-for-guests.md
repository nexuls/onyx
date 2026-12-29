# 0022: Guests connect with WebRTC, and meet at a free Worker

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

[Guests](../plans/m11-guests.md) control a talk from another network, in Onyx or in a browser, and no server may cost money. The host acts first and the guest's screen follows, so each command goes there and back before the guest sees anything. A prototype measured this, and is thrown away.

| "Next" until the answer | Median | p95 |
| --- | --- | --- |
| Direct, same Wi-Fi | 18 ms | 113 ms |
| Direct, a phone on mobile data | 63 ms | 278 ms |
| Through the Worker, both | 617 ms | 740 ms |

## Decision

- **WebRTC data channels,** directly between host and guest. **str0m** speaks it in Onyx, with aws-lc-rs for the encryption.
- **A Cloudflare Worker with a Durable Object for each talk** brings them together, on the free plan. It also passes the talk on where no direct way is found.
- **No TURN server.** STUN servers of others tell us our public address.
- **Commands have a channel of their own,** so that pictures never hold them up. The slide that is on is sent first.

## Consequences

- With a direct way, waiting for the host is hardly felt. Through the Worker it is: this network reaches it in Singapore. Good enough for steps, not for laser and drawing.
- str0m takes only 128 KB to be sent unless told otherwise, and refuses more by its return value alone.
- If ring and aws-lc-rs are both built in, rustls stops the program until one is chosen at the start.
- About 48 more crates. OSV knew of no vulnerability in any of the 141 of the prototype on 2026-12-29. Their licences fit `deny.toml` except for `webpki-roots`, so certificates come from the system.
- **Not tried:** the network of a college or company, Safari, and two ends without IPv6. These are checked with task 4. If a direct way often fails there, the Worker carries the talk, and this record is looked at again.

## Alternatives

- **Everything through the Worker:** simpler, but ten times slower here, and it uses up the free plan.
- **Redis:** its password would be public in our source, so it needs a function in front of it anyway.
- **A TURN server:** costs money, or has limits of its own.

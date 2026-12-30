# The meeting point

Host and guests of a talk find each other here, and guests get the page from it. It runs on the free plan of Cloudflare. It passes messages on and cannot read them. Why it is built so: [0022](../../.agents/decisions/0022-webrtc-for-guests.md) and [0023](../../.agents/decisions/0023-encryption-of-a-browser.md).

The usual one is at <https://onyx.nexul.in>, and Onyx knows it from [`links.rs`](../../foundation/core/src/links.rs).

## Deploy it

You need Node and the account at Cloudflare that has `nexul.in`.

```sh
cd web/meeting
npm install
npx wrangler login
npx wrangler deploy
```

The first time, Cloudflare makes the DNS record and the certificate for `onyx.nexul.in`, which can take some minutes.

**To run your own,** take `routes` and `workers_dev` out of `wrangler.jsonc` first. The last command then prints an address such as `https://onyx-talk.name.workers.dev`. Enter it in Onyx: **Settings, Preview, Meeting point**.

To remove it again: `npx wrangler delete`.

## Work on it

| | |
| --- | --- |
| `npm test` | checks the parts of the page that need no browser |
| `npx wrangler dev` | runs it at `http://localhost:8787`, which Onyx accepts as an address too |
| `cargo run -p onyx-guests --example host -- http://localhost:8787 <folder of pictures>` | a host without Onyx. Lets everybody in, so only for tests |

`worker.js` is the meeting point, and `../page` has the page.

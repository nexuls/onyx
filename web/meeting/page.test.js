// Run with `node --test` in web/meeting.
import assert from "node:assert/strict";
import { test } from "node:test";

import { Kind, Pieces, read, write } from "../page/js/frame.js";
import { Guest } from "../page/js/guest.js";
import { Pulse } from "../page/js/pulse.js";
import { greet, keysOf, readCode } from "../page/js/secret.js";

const state = (number, slide, control = 1) => ({
  t: "state",
  number,
  shown: { number, view: { deck: 1, slide, count: 9, scene: "slide" } },
  time: { passed: 0, is_running: true },
  guests: [{ id: 1, name: "Asha", presence: "here", asks: false }],
  control,
  last: null,
});

function inTalk() {
  const guest = new Guest("Asha");
  guest.connected(0);
  guest.hear({ t: "wait" }, 0);
  assert.equal(guest.stage, "door");
  guest.hear({ t: "welcome", you: 1, pass: [1], acts: 0 }, 0);
  guest.hear(state(1, 0), 0);
  return guest;
}

test("the code is read in any spelling", () => {
  assert.equal(readCode("7k4m-q2xp 9trd"), "7K4MQ2XP9TRD");
  assert.equal(readCode("https://talk.example/#7K4MQ2XP9TRD"), "7K4MQ2XP9TRD");
  assert.equal(readCode("7K4M-Q2XP-9TR0"), null);
});

test("Onyx makes the same of a code", async () => {
  const keys = await keysOf("7K4MQ2XP9TRD");
  assert.equal(keys.room, "f55059d03f51cd6d6a2412a3fabd38d4");
  assert.deepEqual([...keys.door.slice(0, 4)], [0, 239, 213, 66]);
});

test("a message cannot be opened twice", async () => {
  const [one, two] = [await greet(), await greet()];
  const door = new Uint8Array(32);
  const { sealer } = await one.agree(two.ours, door);
  const { opener } = await one.agree(two.ours, door);
  // The keys of the two directions differ, so what we have sealed is not from the host.
  await assert.rejects(opener.open(await sealer.seal(new Uint8Array(3))));
});

test("frames are read as they were written", () => {
  assert.equal(read(write(Kind.words, "Größe")).text, "Größe");
  assert.equal(read(write(Kind.ping, 7)).number, 7);
  assert.equal(read(write(9, "")), null);
});

test("a picture is complete with its last part, in any order", () => {
  const piece = (part) => {
    const data = new Uint8Array(14);
    data.set([1, 0, 0, 0, 1, 0, 0, 0, 5, 0, part, 0, 2, 40 + part]);
    return data;
  };
  const pieces = new Pieces();
  assert.equal(pieces.take(piece(1)), null);
  assert.equal(pieces.take(piece(1)), null);
  const whole = pieces.take(piece(0));
  assert.deepEqual([whole.slide, whole.small], [5, false]);
  assert.deepEqual(whole.parts.map((it) => it[0]), [40, 41]);
});

test("pressing changes nothing until the host says so", () => {
  const guest = inTalk();
  const act = guest.press("next", 10);
  assert.deepEqual(act, { t: "act", number: 1, seen: 1, action: "next" });
  assert.equal(guest.state.shown.view.slide, 0);
  assert.equal(guest.press("next", 20), null, "one at a time");
  assert.deepEqual([guest.waiting(20), guest.waiting(1500)], ["yes", "long"]);
  assert.deepEqual(guest.tick(2500), act, "again, with the same number");
  guest.hear(state(2, 1), 2600);
  guest.hear({ t: "answer", number: 1, outcome: "done" }, 2600);
  assert.equal(guest.state.shown.view.slide, 1);
  assert.equal(guest.waiting(2600), "no");
  assert.equal(guest.delay, 2590);
});

test("without control nothing can be pressed", () => {
  const guest = inTalk();
  guest.hear(state(2, 0, null), 0);
  assert.equal(guest.press("next", 0), null);
});

test("a signal needs no control but a rest", () => {
  const guest = inTalk();
  guest.hear(state(2, 0, null), 0);
  assert.deepEqual(guest.signal("Question", 10), { t: "signal", words: "Question" });
  assert.equal(guest.signal("Question", 3000), null, "not that often");
  assert.ok(guest.canSignal(4010));
  guest.lost();
  assert.equal(guest.signal("Question", 9000), null, "nobody would hear it");
});

test("an older state is not shown", () => {
  const guest = inTalk();
  guest.hear(state(5, 4), 0);
  guest.hear(state(4, 3), 0);
  assert.equal(guest.state.shown.view.slide, 4);
});

test("who has lost the connection comes back with the pass", () => {
  const guest = inTalk();
  guest.lost();
  assert.equal(guest.stage, "returning");
  assert.equal(guest.press("next", 0), null);
  assert.deepEqual(guest.connected(0), { t: "return", version: 1, pass: [1] });
  assert.equal(guest.hear({ t: "sorry", why: "unknown" }, 0).t, "join");
  assert.equal(guest.stage, "knocking");
});

test("a slow line shows its numbers", () => {
  const pulse = new Pulse();
  pulse.begin("direct", 0);
  assert.equal(pulse.quality(0), null, "nothing is made up");
  let now = 0;
  for (let i = 1; i <= 30; i += 1, now += 2000) {
    pulse.got(4000);
    const number = pulse.ask(now);
    assert.equal(pulse.ask(now + 1000), null, "not that often");
    // 80 and 100 in turn, and each tenth is lost.
    if (i % 10) pulse.answered(number, now + 80 + (i % 2) * 20);
  }
  const quality = pulse.quality(now + 3000);
  assert.deepEqual(quality.loss, { lost: 3, of: 30 });
  assert.ok(quality.latency >= 80 && quality.latency <= 100);
  assert.ok(quality.jitter > 15 && quality.jitter <= 20);
  assert.deepEqual([quality.grade, quality.down], ["fair", 2000]);
  pulse.begin("meeting", now);
  assert.equal(pulse.quality(now), null, "another way has other numbers");
  pulse.answered(pulse.ask(now), now + 617);
  assert.deepEqual([pulse.quality(now).grade, pulse.quality(now).loss], ["poor", null]);
});

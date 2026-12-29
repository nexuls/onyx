// Run with `node --test` in web/meeting.
import assert from "node:assert/strict";
import { test } from "node:test";

import { Touches } from "../page/js/board.js";
import { Deck } from "../page/js/deck.js";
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

const stroke = (...points) => ({ t: "stroke", points, tint: "red", width: 324 });
const drawn = (number, change) => ({ t: "drawn", number, change });

test("a line is there when the host tells it, and never before", () => {
  const guest = inTalk();
  assert.ok(!guest.canTouch, "an older host draws nothing for guests");
  guest.touch({ press: { brush: "eraser", at: [0, 0] } });
  assert.deepEqual(guest.touches(), []);
  guest.hear(drawn(1, "blank"), 0);
  assert.ok(guest.canTouch);
  const press = { press: { brush: { pen: { tint: "red", thickness: "thin" } }, at: [1, 2] } };
  guest.touch(press);
  for (const at of [[3, 4], [5, 6]]) guest.touch({ pull: { to: [at], even: false } });
  assert.deepEqual(guest.touches(), [
    { t: "touch", number: 1, seen: 1, touch: press },
    { t: "touch", number: 2, seen: 1, touch: { pull: { to: [[3, 4], [5, 6]], even: false } } },
  ]);
  assert.deepEqual(guest.board.on(0), []);
  guest.hear(drawn(2, { marks: { slide: 0, at: 0, gone: 0, marks: [stroke([1, 2])] } }), 0);
  const before = guest.board.on(0)[0];
  guest.hear(drawn(3, { grow: { slide: 0, at: 0, points: [[3, 4]] } }), 0);
  assert.deepEqual(guest.board.on(0)[0].points, [[1, 2], [3, 4]]);
  assert.notEqual(guest.board.on(0)[0], before, "it is painted anew");
  guest.hear(state(2, 0, null), 0);
  assert.ok(!guest.canTouch);
});

test("who has missed a change asks for everything", () => {
  const guest = inTalk();
  const marks = (...all) => ({ marks: { slide: 0, at: 0, gone: 0, marks: all } });
  guest.hear(drawn(1, "blank"), 0);
  assert.deepEqual(guest.hear(drawn(3, marks(stroke([1, 1]))), 10), { t: "ask_for_drawings" });
  assert.equal(guest.hear(drawn(4, marks()), 20), null, "once is enough");
  assert.deepEqual(guest.board.on(0), []);
  guest.hear(drawn(5, "blank"), 30);
  guest.hear(drawn(6, marks(stroke([1, 1]))), 30);
  assert.equal(guest.board.on(0).length, 1);
  assert.equal(guest.hear(drawn(2, "blank"), 40), null);
  assert.equal(guest.board.on(0).length, 1, "an old one is late");
});

test("whoever comes as another guest sees drawings again", () => {
  const guest = inTalk();
  for (const number of [1, 2, 3]) guest.hear(drawn(number, "blank"), 0);
  guest.lost();
  guest.connected(0);
  guest.hear({ t: "sorry", why: "unknown" }, 0);
  guest.hear({ t: "welcome", you: 2, pass: [2], acts: 0 }, 0);
  assert.equal(guest.board, null);
  guest.hear(drawn(1, "blank"), 0);
  assert.ok(guest.board);
});

test("only the last place of the laser is sent", () => {
  const touches = new Touches();
  for (const point of [[1, 1], [2, 2], null]) touches.add({ point }, 1);
  assert.deepEqual(touches.take().map((it) => it.touch), [{ point: null }]);
  const long = Array.from({ length: 65 }, (_, i) => ({ pull: { to: [[i, i]], even: false } }));
  for (const touch of long) touches.add(touch, 1);
  assert.deepEqual(touches.take().map((it) => [it.number, it.touch.pull.to.length]), [[2, 64], [3, 1]]);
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

test("a talk that cannot be is not shown", () => {
  const guest = inTalk();
  for (const [slide, count] of [[1, 4e9], [9, 9], [-1, 9], [0.5, 9], ["1", 9]]) {
    const wrong = state(5, slide);
    wrong.shown.view.count = count;
    guest.hear(wrong, 0);
    assert.equal(guest.state.number, 1, `${slide} of ${count}`);
  }
  const drawn = (number, change) => guest.hear({ t: "drawn", number, change }, 0);
  let number = 1;
  drawn(number, "blank");
  const mark = { t: "stroke", points: [] };
  for (const marks of [{ at: -1, gone: 0 }, { at: 1, gone: 0 }, { at: 0, gone: 9 }]) {
    const change = { slide: 0, marks: [mark], ...marks };
    assert.equal(drawn((number += 1), { marks: change })?.t, "ask_for_drawings");
    drawn((number += 1), "blank");
  }
  guest.hear(state(5, 3), 0);
  assert.equal(guest.state.number, 5, "it goes on");
});

test("slides that cannot be take no room", () => {
  const deck = new Deck();
  for (const slide of [-1, 10_000, 4e9, "x"]) deck.describe({ deck: 1, slide, size: [10, 10], note: null });
  assert.equal(deck.number, 0);
  for (const size of [[0, 9], [9, 1e9], [9], "99", null, [NaN, 9]]) {
    deck.describe({ deck: 1, slide: 2, size, note: null });
    assert.equal(deck.size(2), undefined);
  }
  deck.describe({ deck: 1, slide: 2, size: [960, 540], note: null });
  assert.deepEqual(deck.size(2), [960, 540]);
  deck.add({ deck: 1, slide: 2, small: false, parts: [new TextEncoder().encode("<svg onload=x>")] });
  assert.equal(deck.picture(2), undefined, "only pictures are");
});

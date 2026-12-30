# M11: Guests in a talk

**Goal:** somebody in another place controls a talk that is given with Onyx, from Onyx or from a browser, without an account and without a server that costs money.
**Features:** TLK-01 to TLK-10, listed [below](#features). They are in [features](../product/features.md) as well.

**Status:** planned on 2026-12-28, and its open questions are [decided](#decided-by-the-user). [Task 1](#1-the-speaker-view-in-the-tab) is built, and [task 2](#2-prototype-of-the-connection-thrown-away-afterwards) has shown that the connection works. [Task 3](#3-protocol-and-rules) has the rules. [Task 4](#4-guests-in-the-browser) is built. [Tasks 5](#5-the-status-bar) to [9](#9-together) are built, and only [the real talk](#the-real-talk) is left. Separate from [M7](m7-preview.md), which it builds on. The numbers of the milestones stay as they are and say nothing about the order. No voice. A chat comes with [M12](m12-shared-pdf.md), where guests work on a PDF together. It follows when everything here is done.

## Exit criteria

- [x] F5 in a tab opens the slides in a window of their own, and the tab becomes the speaker view
- [x] A guest in another network joins with the link in a browser, and another with the code in Onyx. Both wait until the host admits them
- [x] Everybody sees who is there and who has control. Never more than one guest has it
- [x] What a guest does is seen on the host's slides first, and only then on the guest's screen, also on a slow line
- [x] It works between home Wi-Fi, a phone on mobile data and the network of a college or company
- [x] Pulling the host's network cable does not disturb the slides for the audience
- [x] The status bar tells how good the connection is, on both sides
- [x] A hostile guest can do nothing but what is in the [list of commands](#what-a-guest-can-send)

## How it goes

1. **The host presents** a document from its tab. The slides open in their window, and the tab becomes the speaker view.
2. **The host presses "Remote control".** Onyx shows a code, a link and the link as a QR code.
3. **The guest joins** in one of two ways, and gives a name:
   - The link opens the speaker view in a browser, also on a phone.
   - The code goes into "Join a presentation" in Onyx, which opens a tab.
4. **The guest waits.** The host sees "Asha wants to join" with *Admit* and *Refuse*. The audience never sees it.
5. **The guest sees the speaker view** with the same slides, notes and time, and with fewer controls. Without control, they only watch.
6. **The host hands control to one guest,** or to nobody. Giving it to another takes it from the first. Only the host decides this: a guest can ask for control, but not pass it on. The host can always act too, and take it back at any moment.
7. **Everybody sees** the list with the host and the guests, who has control, and what was done last: "Asha went to slide 12".
8. **A guest with control acts.** The host is not asked again. The host's Onyx does it first, and the guest's screen follows.

## The speaker view in a tab

"Speaker view" stays the name. Other programs call the same thing presenter view: the slide, the next one, notes and time. Guests are one more part of it, not a reason for a second panel.

```text
╭ Slides.pdf ╮──────────────────────────────────────────────────╮
│ 0:12:31 ❚❚ ↺   14:05              ⌁ Remote control    ■ End   │
│ ┌───────────────────────────────────┐  Next · 13              │
│ │                                   │ ┌─────────────────┐     │
│ │                                   │ │                 │     │
│ │          the slide that is on     │ └─────────────────┘     │
│ │                                   │  Notes                  │
│ │                                   │  Begin with the harbour │
│ │                                   │  and name the two …     │
│ └───────────────────────────────────┘                         │
│  ‹ 12 / 44 ›  │ ➤ ◉ ✎ ⌫ T ▢ │ ▦ ◧ ⬓ ● ○                       │
├───────────────────────────────────────────────────────────────┤
│ 3 guests · Asha has control            42 ms · direct · 0 lost│
╰───────────────────────────────────────────────────────────────╯
```

- **Above:** what concerns the whole talk: time, clock, remote control, end.
- **Left:** the slide, as large as possible, with its tools right below it.
- **Right:** the next slide, and below it the tabs "Notes" and "Guests" while the talk is shared. Above the notes stands who has control. Whoever asks to join shows in both tabs.
- **Narrow panes:** the right side goes below the slide. If that is too narrow as well, the next slide goes first, then the tools. The slide, the steps and "End" always stay.

### What changes for presenting

| Today | Then |
| --- | --- |
| Starts from a tab, the quick preview and the sidebar | Only from a tab, also in Geode. The other two have no button, and F5 does nothing there |
| The speaker view is a window, opened with a second screen or with `P` | It is the tab, always |
| `P` opens and closes the speaker view | `P` goes back and forth between the slides and the tab |
| `X` swaps the two windows | Moves the slides to another screen, where the system allows it |
| Escape ends the talk, in both windows | Escape in the slides ends it. In the tab it only puts a tool away, so that nobody ends a talk by accident. "End" ends it |
| The grid is hidden from the audience if there is a speaker window | It opens where it was asked for: in the slides or in the tab |

- **With one screen** the slides cover Onyx, as today, with the floating toolbox. `P` brings the tab to the front.
- **The talk belongs to its tab.** Other tabs can be opened meanwhile, and the foot of the sidebar shows "Presenting 12 / 44" with the way back. The tab is kept, so that no other file takes its place.
- **Closing** the tab or the window during a talk asks first, as for a running terminal.
- **At the end** the tab is the document again, at the last slide. After a restart it is only the document.

## Features

| ID | Feature | Task |
| --- | --- | --- |
| TLK-01 | Speaker view in the tab, presenting only from tabs | 1 |
| TLK-02 | Remote control with code, link and QR code | 4 |
| TLK-03 | Asking to join, admitting, refusing and removing | 4 |
| TLK-04 | Speaker view in a browser, on computers and phones | 4 |
| TLK-05 | Handing control to one guest or to nobody, with a list that all see | 4 |
| TLK-06 | Quality of the connection in the status bar | 5 |
| TLK-07 | Joining from Onyx with the code | 6 |
| TLK-08 | Buttons of the host that send a signal | 7 |
| TLK-09 | Laser and drawing by the guest | 8 |
| TLK-10 | Chat | [M12](m12-shared-pdf.md) |

## The host acts first

A guest who sees the slide change knows that it has changed for the audience. Nobody on the host's side approves an action: whoever has control was trusted when they got it, and Onyx carries it out at once. The rule holds for everything a guest does, not only for changing slides.

```text
guest: Next, seen on 12 ─► host: has control? still on 12? ─► slide 13 is drawn
guest: shows 13 ◄──────────── state 57: slide 13 ◄──────────── for the audience
```

- **A guest's Onyx or page cannot change its own state.** It can only send a command and take the state that the host sends. This is in the types: the model of a guest has no function that goes to a slide.
- **The host answers when the slide is drawn** in the window of the audience, not when the command arrives. If a slide cannot be drawn, the answer says so.
- **Meanwhile** the button shows that it waits. After one second it says "Waiting for the host".
- **Nothing is skipped.** Each command says which slide it was meant for, and one that comes too late is dropped. Each has a number, so sending it again does not do it twice.
- **The state is sent whole** (slide, scene, time, guests, control) with a growing number. A guest who missed something is right again with the next one.
- **It stays fast,** because the pictures of the slides are already there. Only a few bytes travel, once there and once back.

### What a guest can send

| Command | Who |
| --- | --- |
| Ask to join, ask for control, leave | every guest |
| Send a signal | every admitted guest |
| Next, back, first, last, go to a slide | the one who has it |
| Black, white, back to the slide | the one who has it |
| Laser, then pen, shapes, text and undo | the one who has it |

Only the host can end the talk, admit, remove, hand over control, change the time and change the buttons. No command names a file or a program.

## The connection

```text
1. Meeting    host ◄── small free Worker ──► guest    a few messages
2. The talk   host ◄════════ direct ═══════► guest    WebRTC data channels
3. Otherwise  host ◄──── same Worker ──────► guest    if 2 cannot be had
```

- **WebRTC,** because browsers have it and it goes straight from one computer to the other. The host talks to each guest, and guests never to each other.
- **The meeting point** is a Cloudflare Worker with a Durable Object for each talk, on the free plan. It passes messages on and cannot read them. A Redis would need such a function in front of it anyway, since its password would be public in our source.
- **No TURN server.** Where a direct way is impossible, often on mobile and company networks, the Worker passes on the talk as well. Commands and slides are small enough for that.
- **One address is a setting:** the Worker serves the page as well. `https://onyx.nexul.in` is built in, from `foundation/core/src/links.rs`.

### Free, and its limits

The free plan allows 100,000 requests and 13,000 GB-s [each day](https://developers.cloudflare.com/durable-objects/platform/pricing/). 20 incoming messages count as one request, outgoing ones are free, and a sleeping room uses no time.

- Direct talks need only a few requests for each guest.
- Talks through the Worker keep their room awake. At 128 MB, the limit is about 28 hours a day for all users of Onyx together.
- Above that, new guests cannot join until 00:00 UTC. Onyx says so. Direct talks go on.
- Anybody can call a public Worker, so it limits the size of messages, guests in a room and attempts from one address. That slows down abuse, but cannot rule it out.

### Safety

- **The code** has 12 letters and digits, such as `7K4M-Q2XP-9TRD`. The room and a key are made from it, with [what browsers have built in](../decisions/0023-encryption-of-a-browser.md). The link has the same code behind a `#`, which browsers do not send to the server.
- **The code only opens the door.** The host still admits everybody. Host and guest agree on a key of their own, so that guests cannot speak for each other when the Worker passes messages on.
- The code ends with the talk. A new start of remote control makes a new one, and "Others can ask to join" lets nobody else in.
- **Guests never get the file,** only pictures of the slides, and the notes. "Guests see my notes" is beside the code, and on.
- What comes from outside is parsed once into the types of the protocol, with limits of size and number. In Onyx, pictures from the host are decoded by a helper process ([0013](../decisions/0013-decoding-process.md)).
- **A direct connection shows both sides the IP address of the other.** "Never connect directly" is a setting.
- Nothing touches the network before "Remote control" or "Join" is pressed.

### When something fails

| What | Then |
| --- | --- |
| A guest loses the connection | They see "Reconnecting", and controls are off. They return without being admitted again |
| It was the one with control | The place is kept for 20 seconds, then nobody has control |
| The host loses the network | The slides go on. Guests are told, and get the state when it is back |
| The meeting point is down | Nobody new can join. Direct guests stay |
| Onyx and page speak different versions | Said in words. Pages for old versions stay online |

## The status bar

The status bar of the pane tells about the connection while the speaker view is in front. A click opens the details, on the host's side with a line for each guest.

| Shown | What it is |
| --- | --- |
| **Latency** (42 ms) | there and back, measured every few seconds |
| **Action delay** (68 ms) | from pressing a button until the host has shown the slide and said so. This is what is felt |
| **Way** | direct, or through the meeting point |
| **Loss and jitter** | answers that never came, and how much the latency varies |
| **Speed** | what really goes up and down now. There is no speed test, which would only use up the line |
| **Slides loaded** | 18 of 44, on the guest's side |

- The host's bar shows the guest with control, otherwise the slowest one. Good, fair and poor differ in words, not only in colour.
- One-way delay cannot be measured without equal clocks, so it is not claimed.
- If status bars are turned off, a sign for the quality stands beside "Remote control". The page has the same line at its foot.

## Signals

- The host makes buttons in the settings, each with words, an icon and a colour. Onyx brings a few: "5 minutes left", "Louder, please", "Question".
- A press shows it large in the speaker view for a moment, with the name of the guest, and all guests see it. The audience never does.
- A guest can send one every few seconds.
- **They run no programs.** A code that got into wrong hands would otherwise open the host's computer.

## How it is built

| Part | Owns |
| --- | --- |
| `foundation/talk` | The protocol: commands, state, versions, limits and encryption. No GPUI and no network |
| `slices/guests/logic` | Who is there, who has control, what a command may do, reconnecting, measuring. Behind it the network |
| `slices/guests/ui` | Code and QR code, list of guests, the question at the door, the dialog for joining, the parts of the status bar |
| `slices/preview` | The talk and the speaker view, for the host's own document and for slides from elsewhere |
| `app/onyx` | Connects the two, since slices do not know each other |
| `web/page` | The page. HTML, CSS and JavaScript without a build |
| `web/meeting` | The Worker |

The slice is not called `remote`, which is the name for [servers](roadmap.md#m5-remote).

- **One way for all commands.** Keys, buttons and guests turn into one `TalkCommand`. Built with task 1, in `show/command.rs` of `preview`.
- **Slides from two sources.** `Presentation` and its views hold a `Document`. They get an enum instead: a document of our own, or pictures that arrive. This is the largest change to code that exists.
- **`Presentation` is the talk,** and `TalkView` shows it in the window for the audience or in the tab. Built with task 1.
- **str0m** for WebRTC. It has no threads and no runtime of its own, so [0005](../decisions/0005-blocking-io-threads.md) holds: one thread for each shared talk owns the sockets. It does not look for our public address, so we ask a public STUN server.
- **Pictures** are about 1600 pixels wide. The slide that is on comes first, then its neighbours, then small pictures of all for the grid, then the rest.

## Tasks

In order. Each one ends with the project building and tests passing. Task 1 is useful without any guest.

### 1. The speaker view in the tab

- Everything in [the speaker view in a tab](#the-speaker-view-in-a-tab), with `TalkCommand` as the only way to change a talk.
- The guide, its pictures and the list of shortcuts follow.
- **Done when:** a talk is given with one screen and with two, on Wayland and X11, and the tests of today pass in their new form.

Built on 2026-12-28, see [0021](../decisions/0021-speaker-view-in-the-tab.md). Tried on virtual X11 screens, one and two. **Still open:** Wayland, and real screens.

- A row of tools that is too wide takes two lines, instead of moving into a menu.

### 2. Prototype of the connection, thrown away afterwards

- Onyx to Chrome, Firefox and Safari, and Onyx to Onyx. Between home Wi-Fi, mobile data and a college or company network.
- Measure: how often it is direct, latency, time until the first slide, and the same through the Worker.
- **Done on 2026-12-29,** see [0022](../decisions/0022-webrtc-for-guests.md). Built outside of this repository, and not needed any more.
- **Found on real networks,** on 2026-12-29, with a host on home Wi-Fi and a guest in Chrome 159 on a phone. One test each, so these are first numbers. The guest of the second test left the name of the network empty; the user says it was mobile data.

  | | Same Wi-Fi | Mobile data |
  | --- | --- | --- |
  | Direct | yes, IPv6 | yes, IPv6 |
  | Time to connect | 1.5 s | 1.4 s |
  | "Next" until the answer, median and p95 | 18 and 113 ms | 63 and 278 ms |
  | The same through the meeting point | 617 and 740 ms | 618 and 671 ms |
  | First slide, direct and through the meeting point | 0.2 and 1.8 s | 0.6 and 4.5 s |
  | All 44 slides, direct and through the meeting point | 3 and 12 s | 3.5 and 14 s |

  - The way through the meeting point is slow because this network reaches `workers.dev` in Singapore. It does for joining, and is only a last resort for control.
  - Both direct ways used IPv6 without NAT. Nothing is known yet about two ends that have only IPv4.
- **Found on one computer:**
  - Firefox 162, Chromium 161 and a second str0m connect to a host with str0m. Command and answer take about 1 ms directly.
  - str0m refuses more than 128 KB that wait to be sent, and says so only by its return value. At 100 ms of latency that allows 9 Mbit/s. With 1 MB it was 33.
  - With 100 ms and 1% of packets lost, a direct way carried only 1 Mbit/s, and 44 slides of 150 KB took 46 s. TCP through the local meeting point took 9 s. So pictures have to be small, the slide that is on goes first, and commands need a channel of their own.
- **Done when:** the numbers are in a decision record. If str0m does not hold, another WebRTC library is tried. The rest of this plan stays.

### 3. Protocol and rules

- `foundation/talk` and the logic of `guests`, tested with a network made of channels that delays, loses and repeats messages.
- Slides from two sources in `preview`.
- **Done when:** tests show that two guests can never have control together, that a late "Next" does nothing, and that a guest never shows a slide before the host.

Built on 2026-12-29. What the plan did not say:

- **"Late" is stricter than another slide.** Each view that the audience gets to see has a number, and an act names the one that its guest saw. While a slide is still being drawn, every act is late. So two people who press "Next" together go on by one slide.
- **A guest has one act at a time.** Pressing again before the answer does nothing.
- **A place is kept for ten minutes** after the connection is lost, control for 20 seconds. Two guests with the same name get a number.
- **Left for task 4,** where they can be tried: the encryption, limits on how often a guest may speak, in which order pictures are sent, and turning what a guest wants into a `TalkCommand`.

### 4. Guests in the browser

- What [task 3](#3-protocol-and-rules) has left, the Worker, the page, the code, the door, the list and control. The layout for phones has large buttons for back and next, notes and time.
- Tried as well in the network of a college or company, in Safari, and between two ends without IPv6, which the prototype has not seen.
- **Done when:** the workflow above works from step 1 to 8 with a browser in another network.

Built on 2026-12-29, but for the tries in real networks. What the plan did not say:

- **A guest always begins through the meeting point** and changes to the direct way when it stands, usually within half a second. If that breaks, they come back with their pass. There is never a way back within one connection, which would need rules for messages that were lost.
- **Pictures are sent as fast as the line takes them.** The host watches how late the answers come. A command never waits behind more than what the line carries in a quarter of a second.
- **"The audience sees it"** is said after the frame with the slide was drawn. If the window with the slides is covered, no frame comes, so after 100 ms it counts as seen.
- **Guests did not see what the host draws** until [task 8](#8-laser-and-drawing-by-the-guest).
- **Loading the page again** needs no new admission. A phone stays awake while the page is open.

### 5. The status bar

- Measuring on both sides, the line and its details.
- **Done when:** a line that is made slow on purpose shows the right numbers.

Built on 2026-12-29. What the plan did not say:

- **The details are in the tab "Guests",** below the cards. A click on the status bar goes there, and another one back to the notes. So they need no window of their own, and work without a status bar as well.
- **Loss has a channel of its own** where nothing is sent twice. On the others a lost packet only comes later. Through the meeting point there is no such channel, so loss is not claimed there.
- **Asked every 2 seconds directly,** and every 4 through the meeting point, which costs somebody. The numbers are from the last 30 questions.
- **The host's "Slide change"** is its own part plus the latency. The guest measures the whole.
- **Good** is up to 150 ms, 50 ms of jitter and 4% lost, **fair** up to 400 ms, 150 ms and 12%. These are guesses until a real talk.
- **Without status bars** the button "Remote control" has the word, such as "3 guests, good connection".

### 6. Guests in Onyx

- "Join a presentation" in the menu, with a shortcut and its own tab. That tab does not return at the next start.
- **Done when:** a guest in Onyx and one in a browser see the same, and control goes from one to the other.

Built on 2026-12-29. What the plan did not say:

- **The code or the whole link** can be entered. A link also says where to meet, so a guest needs no settings even if the speaker has another meeting point.
- **The view is the speaker view itself,** in another role: `Presentation` has the stage of a speaker or the seat of a guest. In a seat, keys and buttons only make a wish, and only what the speaker's computer says changes the slide.
- **Which act a wish becomes** is found by the rules: "next" if it is the next slide, or else its number. So the check for what the guest had seen works the same as in the browser.
- **All slides (`G`) are for the guest alone,** and only with control, as in the browser.
- **The tab closes without a question,** since nothing is lost with it. It is written to the session as if it were not there.
- **One visit at a time** in each window, and in each folder of Geode.

### 7. Signals

- The buttons in the settings, on the page and in Onyx, and what all of them see after a press.
- **Done when:** a guest without control presses one, and the speaker and all guests see it, but not the audience.

Built on 2026-12-29. What the plan did not say:

- **A signal is a part of the state** for the six seconds in which it is shown, and the host takes it out again. So no guest needs a clock for it, whoever comes back sees the right thing, and nobody joins into an old one.
- **A guest sends only the words of a button.** The host looks for them among its own, so nothing that a guest makes up is ever shown. If the button was changed meanwhile, nothing happens.
- **It is not sent again if it gets lost.** "Louder, please" half a minute later would only confuse.
- **Three at a time are shown,** one of each guest, the newest first.
- **The version stays the same.** An older host has no buttons to offer, and an older guest passes over what it does not know.
- **Colours are names,** and each side has its own shade for them, so that they can be read in every theme.

### 8. Laser and drawing by the guest

- The same rule: a line appears for the guest when the host has drawn it. On slow lines it follows the hand late, so the action delay stays in sight.
- **A guest sends what the hand does,** never what is drawn: press, pull, lift, point, write, undo. The host does it with a second hand on the same slide.
- **The host sends what has changed,** to all guests and whoever has drawn it. Each guest has numbers of their own, and one who misses a number asks for everything. A new connection begins with everything.
- **Both sides wait 30 ms at most** and put into one message what happened until then. For the host that is longer than a frame, so the audience sees it first.
- **When control is taken,** or the slide changes, a line that was begun ends there. Touches for another slide are dropped.

### 9. Together

- A real talk with a guest in another place. Guide, limitations, and hostile messages against host and page.

Built on 2026-12-29, but for the real talk, which needs people in two places. What the plan did not say:

- **A slide has a limit for guests,** in points and in length of lines, since long lines cost as much to paint as many points. Without it, a program with control made each slide take 2 to 5 seconds. Taking away always works.
- **What a guest does gets a fifth of the time** of the app at most, 100 ms at once. The rest is dropped.
- **Whoever takes no data is let go:** a guest after 16 MB, the meeting point after 64 MB.
- **The page checks the host as well:** slides out of billions, or without a size, are not shown.

#### The real talk

By hand, with the page deployed and Onyx started anew:

- [ ] A guest in another home with a browser, and one with Onyx. Change slides, draw, send a signal
- [ ] A phone on mobile data: draw with a finger, lock the screen and come back
- [ ] Safari on an iPhone or a Mac
- [ ] A network of a college or company. "Through the meeting point" is fine there

## Risks

| Risk | Answer |
| --- | --- |
| str0m is made for servers, and less tested between two computers | Task 2 comes before everything that depends on it |
| Slides open on the wrong screen on Wayland, and `X` no longer helps | The slides can leave full screen, be moved and return to it. Tried in task 1, before the old way is removed |
| Rebuilding the speaker view breaks presenting, which works today | Task 1 stands alone, with the tests of today |
| The free plan changes or ends | The Worker is small, its address is a setting, and direct talks hardly need it |
| New libraries have licences that we do not allow | `cargo deny` in task 2, before the choice |

## Decision records to write

- With task 1: the speaker view is a tab, [0021](../decisions/0021-speaker-view-in-the-tab.md).
- With task 2: WebRTC, str0m, and the meeting point on a free plan, [0022](../decisions/0022-webrtc-for-guests.md).
- With task 4: the encryption, and a page without a build, [0023](../decisions/0023-encryption-of-a-browser.md).

## Decided by the user

On 2026-12-28:

1. **Only the host manages control.** Guests can neither take it nor pass it on.
2. **Guests see the notes,** unless the host turns that off.
3. **Up to 20 guests.** Each slide is sent to each of them, so the host's upload is the limit.

## Not included

- Voice and pictures of people.
- Sharing the screen, films, or the movements in slides.
- Showing the talk to a large audience through the link.
- Buttons that run programs.

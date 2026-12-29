# Giving a talk

Onyx can present PDFs and, with LibreOffice installed, PowerPoint and Impress slides.

![A slide with the toolbox](../images/talk.png)

Open the document in a tab and press `F5`. It starts with the page you are looking at. The sidebar and the quick view only show documents.

## During the talk

| Key | Does |
| --- | --- |
| Right, `Space`, a click | next slide |
| Left, the right mouse button | back |
| a number, then `Enter` | go to that slide |
| `G` | all slides |
| `B`, `W` | black or white screen, for when people should look at you |
| `L` | laser |
| `Esc` | puts a tool away, then ends the talk (in the slides) |

Move the mouse to see the **toolbox** at the bottom. Everything above is in there too, and you can drag it to another corner.

## Drawing on slides

| Key | Does |
| --- | --- |
| `D` | pen |
| `T` | text |
| `R` | shapes: line, arrow, rectangle, ellipse. Press again for the next |
| `E` | eraser |
| `Ctrl+Z` | undo |
| `C`, `Shift+C` | clear this slide, clear all |

Drawings stay while the document is open. **They are never saved.**

## Speaker view

![The slide with its tools, the next slide, and the notes](../images/speaker-view.png)

The slides open in a window of their own, and **the tab becomes your speaker view**: the slide with its tools, the next one, your notes (from `.pptx` and `.odp`), the time and a clock. In a small pane, only the slide and the most important buttons are left.

| Key | Does |
| --- | --- |
| `P` | goes back and forth between the slides and the tab |
| `X` | moves the slides to another screen |
| `F` | makes the slides a window that you can move, and fills the screen again |

- **With one screen** the slides cover Onyx. Press `P` to look at your notes.
- **Other tabs** can be used during the talk. A click on "Presenting" at the foot of the sidebar brings you back.
- **`Esc` in the tab does not end the talk.** Press "End", or `Esc` in the slides. Closing the tab asks first.
- `G` and numbers that you type in the tab are not shown to the audience.

## Guests and remote control

Somebody in another place can follow the slides in a browser, and change them if you allow it. They need no account and install nothing.

1. Press **Remote control** in the speaker view. You get a code, a link and a QR code.
2. Send the link, or let somebody scan the picture. They enter a name and ask to join.
3. Press **Admit**. They see the slide, the next one, your notes and the time.
4. In the tab **Guests**, everybody has a card, and the one with control stands out. Click a guest to give them control, and click again to take it back. Only one guest has it at a time. You can always change slides yourself.

![The speaker view with the guests as cards](../images/talk-guests.png)

This is what the guest with control has in the browser:

![The slide with a line under a word, and buttons for the tools and slides](../images/talk-page.png)

- **Your audience sees a change first,** and the guest right after it. So a guest never talks about a slide that is not on yet. If the slides are hidden behind something else, nobody waits for them.
- **Guests get pictures of the slides, never the file.** They see what is drawn on them, and your laser.
- **The guest with control can draw too,** with the same tools and keys, also with a finger on a phone. A line begins on your computer and comes back to the guest, so on a slow line it follows the hand a little late. Everybody shares the same drawings: `Ctrl+Z` takes back the last one, whoever made it. A very full slide takes no more lines of guests until something is erased.
- **You are "Host" for your guests.** The pencil on your card changes that name, and Onyx remembers it.
- **The tab Notes** shows who has control, who asks for it and who wants to join, above your notes. Guests have the same two tabs.
- **The status bar** tells how good the connection is: for the guest with control, and otherwise for the worst one. Click it for all numbers. Guests have the same line at the foot of their page. Without status bars, the button above says whether it is good, fair or poor.
  - **Latency** is the time there and back. **Slide change** is what a guest feels: from pressing "Next" until your audience sees it and the guest knows.
  - **Through the meeting point** is slower than **direct**. It is used when the networks allow nothing else.
- **Your notes** go to all guests. Switch off "Guests see my notes" if they should not.
- **If a guest loses the connection,** they come back by themselves. Control waits for them for 20 seconds.
- **If you lose yours,** the slides go on as if nothing had happened.
- **Guests find you through a meeting point** at `onyx.nexul.in`, a small program that only passes messages on. You can [run your own](../../web/meeting/README.md) for free, and enter its address in **Settings, Preview, Meeting point**.
- At most 20 guests. There is no sound: call each other for that.

### Signals

Guests have buttons to tell you something without a word: "5 minutes left", "Louder, please" and "Question". They need no control for that.

- **A press shows it large over your slide** for a few seconds, with the name of the guest. All guests see it as well. Your audience never does. If the slides cover your only screen, press `P` to see the speaker view.
- **Make your own** in **Settings, Preview, Signals from guests:** up to eight, each with words, an icon and a colour. Changes count at once, also during a talk. Without any, guests have no such buttons.
- **A guest can send one every few seconds.**
- **They only show words.** No button of a guest can start a program or open a file.

### Join from Onyx

Guests who have Onyx need no browser. Press `Ctrl+Alt+J`, or choose **Join a presentation** in the menu of a folder's background. Enter the code or paste the link, and your name. After the speaker lets you in, the tab shows the slides, the notes and the time.

- **Ask for control** tells the speaker that you would like to change slides. With control, the keys of a talk work in the tab: arrows, `Home`, `End`, numbers, `G`, `B` and `W`.
- **The buttons above the notes** send a [signal](#signals) to the speaker, also without control.
- **Leave**, or closing the tab, ends your visit. The tab does not come back when you start Onyx again.
- **The status bar** tells how good the connection is, and how many slides are here already.

What guests and the meeting point can learn is under [privacy](15-safety-and-privacy.md#privacy).

## Before an important talk

- If the slides are on the wrong screen, press `X`. If that does nothing, as on X11, press `F`, move the window by hand, and press `F` again.
- This was **not yet tried with two real screens**. Try it in the room, and keep another way to present.

# M12: A PDF for many hands

**Goal:** several people read a PDF together, draw on it and discuss it in writing, from Onyx or a browser. Drawing on a PDF and saving that is useful alone as well, and comes first.
**Features:** SHR-01 to SHR-09, listed [below](#features).

**Status:** planned on 2026-12-29, after a wish of the user. It begins when [M11](m11-guests.md) is done, as they decided. Only the shared part of the rules is built, see [how it is built](#how-it-is-built).

## Exit criteria

- [ ] Somebody draws on a PDF, saves it as a new one, and another program shows the drawings
- [ ] Three people in different networks draw on the same page at the same time, and all have the same page in the end
- [ ] Nobody can take back or erase what somebody else drew, except for the host
- [ ] The host stops one guest from drawing, and that guest can still read and follow
- [ ] A comment on a place has answers, and is found again after saving
- [ ] The original file is the same, byte for byte, after all of that

## How it differs from a talk

Joining is the same: code, link, door, names, coming back. What happens inside is not.

| | A talk | A shared PDF |
| --- | --- | --- |
| Who acts | One guest, or nobody | Everybody at once |
| What one sees | The slide of the host | Any page, or the one of somebody who is followed |
| Drawing | The host first, then the guest | One's own line at once, then through the host to the others |
| Taking back | One history for each slide | Only one's own marks. The host can remove any |
| Afterwards | Thrown away | Saved, if somebody wants |

- **One's own line is there at once,** because no audience has to see it first. It looks a little lighter until the host has it. On a slow line it still follows the hand.
- **The host decides the order.** All apply the same marks in the same order, so all pages are the same. A mark that the host refuses goes away again, and says why.
- **The session lives on the host's computer,** since there is no server that costs money. It is over for all when the host ends it.

## Who may do what

| | Host | Guest | Guest who only watches |
| --- | --- | --- | --- |
| Read, follow somebody | yes | yes | yes |
| Draw, highlight | yes | yes | no |
| Comment, answer, chat | yes | yes | yes |
| Take back and erase | everything | their own | no |
| Admit, remove, allow drawing, end | yes | no | no |

**Everybody may draw when they come in.** The host can turn that off for each guest, and on again at any moment.

## Discussing

In writing only. There is no call in Onyx, and none is planned.

- **Comments** are pinned to a place on a page, with answers below. They can be marked as settled.
- **A chat** beside the pages is for everything else. It is the same as TLK-10, so a talk can have it as well.
- **Who is where:** the list of guests says on which page each one is, and their pointer shows with their name if they are on the same page.

## Saving

- **Always as a new file.** The original is never changed, see [data safety](../architecture/data-safety.md).
- Marks and comments are saved as annotations, as the format provides for, so that other programs show them and can remove them.
- Until they are saved, closing asks first. Onyx also keeps them for the next time it is opened, in case that it crashes.

## Pictures, or the whole file

- **By default guests get pictures** of the pages, and no copy of the file.
- **The host can send the file,** to all or to one guest, and is asked before, since it cannot be taken back.
- **A copy stays in step:** marks and comments of everybody appear on it as on the pictures, and a guest who was away gets what they missed. In Onyx its pages are drawn on the guest's own computer, so they are sharp at once.
- **In a browser** the file is offered as a download, and the page goes on with pictures. A copy that was downloaded is not changed any more; the page offers a new one with all marks.
- When the session is over, the copy in Onyx is an ordinary file with the marks of that moment.

## Features

| ID | Feature | Task |
| --- | --- | --- |
| SHR-01 | Draw, write and highlight on a PDF | 1 |
| SHR-02 | Save that as a new PDF, with annotations that other programs know | 2 |
| SHR-03 | Share a PDF with code, link and door, as in a talk | 3 |
| SHR-04 | Draw together, with marks that know who drew them | 3 |
| SHR-05 | Allow drawing for each guest | 3 |
| SHR-06 | See who is on which page, and follow somebody | 4 |
| SHR-07 | Comments on a place, with answers | 5 |
| SHR-08 | Chat, also in talks (TLK-10) | 6 |
| SHR-09 | Send guests the file, and keep the marks on it in step | 7 |

## How it is built

- **The room is shared already.** In `slices/guests/logic`, `room` (who is in, the door, coming back) and `visit` (the guest's side of it) know nothing of talks. `Host` and `Guest` of a talk stand on them, and a shared PDF gets its own two.
- **Marks need an author and a number.** `Ink` keeps whole pages as steps to go back to, so taking back would undo others. It becomes a list of changes by somebody.
- **`Mark` and its colours** move from `preview` to a crate in `foundation`, since both sides send them.
- **Pages** go to guests like slides, as pictures. Close up, the guest asks for a sharper part. Highlighting needs to know where the letters are, which the host's Onyx does.

## Tasks

1. **Drawing on a PDF alone.** The tools of a talk in the document, and highlighting of words.
2. **Saving.** First a prototype that writes annotations, checked in other programs. `lopdf` is in the project already, and it is not known yet whether it is enough.
3. **Together.** The rules, tested with the made-up network of M11, then the views in Onyx and in the browser.
4. **Who is where,** and following.
5. **Comments.**
6. **Chat.**
7. **The whole file** for guests, kept in step.

## Risks

| Risk | Answer |
| --- | --- |
| Pictures of dense pages are slow on a bad line | Only pages in sight are sent, the small picture first |
| Annotations look different elsewhere, or damage unusual files | The prototype in task 2, with real files. The new file is read again before Onyx says that it is saved |
| The host's upload carries everything for 20 guests | Marks are small, and pages are sent when somebody goes there |

## Decided by the user

On 2026-12-29:

1. **Everybody may draw by default,** and the host can turn that off for single guests.
2. **Discussing is in writing,** without a call.
3. **Presentations are finished first.**
4. **Guests get pictures by default.** The host can send them the full file, and Onyx then keeps the drawings on it in step.

## Not included

- Working on it while the host is away.
- Changing the text of a PDF.
- Other files than PDFs. Office documents can be shared as the PDF that is made of them.

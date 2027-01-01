# Design system: Strata

Onyx is a banded stone: dark layers with thin, bright veins. The interface borrows that structure. Surfaces are layers with clear depth, and colour appears as thin veins that mean something.

Its greys are zinc with a blue cast, near the look of GitHub. Its own tone comes from the jade of the crystal in the [logo](../../assets/brand/README.md), which marks what is chosen or can be pressed. Folders are steel blue. The look is dark, modern and clean, and Strata Light is the same on a light ground.

This direction may change. Colours are in `foundation/theme/src/palette/strata.rs`, sizes in `foundation/ui/src/tokens`, and the [gallery](../../AGENTS.md#commands) shows the result.

## Principles

1. **Files are the brightest thing on screen.** Chrome is quiet; names, thumbnails and previews have the contrast.
2. **Colour carries information.** The vein colour tells you the place or the kind. It is never decoration, and never the only signal.
3. **Depth shows order.** A higher layer is nearer and temporary. The same kind of thing always sits on the same layer.
4. **Motion explains.** Things move from where they were to where they are. Nothing moves just to be noticed.
5. **Dense when asked.** Three densities, so both a laptop trackpad and a large monitor feel right.

## Layout

```text
Onyx  [◆|◇]  ⇤  ╭──────────╮───────────────────────╮ ╭──────────╮──────────────╮
                │ Projects ╰ Downloads   +         │ │ Pictures ╰ +  ─ □ ×     │
▌Home           │ ‹ › ↑  / home / projects    ⌕ ▦  │ │ ‹ › ↑  / … / Pictures   │
 Projects       │ Name             Size   Modified │ │ Name             Size   │
 Downloads      │ ▸ foundation            Today    │ │   beach.jpg      2.1 MB │
                │ ▸ slices                Today    │ │                         │
 Drives         │   Cargo.toml     2.1 KB Today    │ ╰─────────────────────────╯
 System         │   AGENTS.md      4.0 KB Today    │ ╭───────╮─────────────────╮
 ▓▓▓▓▓░         │                                  │ │ Music ╰ +               │
 USB drive      │                                  │ │ ‹ › ↑  / … / Music      │
                │                                  │ │                         │
 Appearance     │                                  │ │                         │
                ├──────────────────────────────────┤ ├─────────────────────────┤
                │ main  2 changed ↑1    6 items    │ │ 12 items              ♪ │
                ╰──────────────────────────────────╯ ╰─────────────────────────╯
```

- **One base layer.** The sidebar lies directly on it, without a border. There is no title bar.
- **The head of the sidebar** has the switch between Onyx and Geode, the name in the usual font, and at the right the button that hides the sidebar. The user asked for this order on 2026-12-28. While it is hidden, the switch and the button are before the first tab.
- **Panes are cards** on the base, with 14 px corners, a hairline and gaps of 8 px. The gap between two areas is also the handle that resizes them.
- **Or they go from edge to edge,** if the user chooses that (`Panes::Joined`, asked for on 2027-01-01): no gaps, no corners, and a hairline where two areas meet. Lines in the sidebar reach that hairline, the handles lie over it, and the focused pane has its accent above the tabs. Never write 8 or 14 px for this. Take it from `cx.strata().panes` with `PaneSizes`, also for what floats above the status bar.
- **Each pane has a status bar** inside its card, as the user asked on 2026-12-26. From left to right: branch, changes and distance to the server, fetch, pull and push; then items or what is chosen, permissions, place in the text and how it is stored. The bell belongs to the window, and stands in the pane at the bottom right. No view has a status line of its own.
- **Tabs are 140 to 196 px wide.** If they need more room, the strip scrolls, and the button for a new one stays at its end. A new tab comes after all others; what is opened from a tab comes beside it.
- **Lines divide the sidebar:** one below the icons for Files, Changes and History in Geode, where a mark in the accent colour shows which is in front, and one above the bottom part. The user asked for icons with tooltips there on 2026-12-26.
- **The bottom of the sidebar** tells what is going on, and has a line of buttons below that, as high as the status bars. Settings is always the first and the menu with the other tools the last. The user arranges what is between them or hides it, for Geode apart if wanted, and asked for that on 2026-12-31. A tool that cannot act on what is in front keeps its place and is switched off; only those for git are left out where there is no repository.
- **A narrow bar leaves out what matters least,** whole parts and never pieces of them (`FittedRow`). The order is the `Rank` in `shell/status_bar.rs`: items, place in the text or connection to guests, whether it is saved, branch, guests, work with the server, changes, permissions, fetch and its neighbours, encoding, indentation, line endings.
- **Each card has a header:** a strip of tabs. The current tab is joined to the content under it. The strip is also where the window is dragged, and the outermost strips hold the window buttons.
- **The focused pane** has a coloured outline, or only a line at its top from edge to edge, but only when there are several.
- **Settings** open as a card over the dimmed window.

Why it is built this way is in [0008](../decisions/0008-panes-as-cards.md).

## Layers

| Token | Holds |
| --- | --- |
| `layer.base` | window, sidebar, strips of tabs |
| `layer.sheet` | file area, preview |
| `layer.raised` | cards, toolbars, inline rename |
| `layer.float` | menus, popovers, palette, dialogs |

Dark theme layers get lighter as they rise. Light theme layers stay near white and separate with a hairline and a soft shadow. All greys lean towards blue.

## Veins

A vein is a 2 to 3 px band of saturated colour. It appears in exactly four roles:

- the current place in the sidebar
- volume capacity
- job progress
- the edge of a drop target

Planned: pinned places have their own colour, which also marks their tabs, so that several open tabs are easy to tell apart.

File kinds use a separate, calmer set of hues on their icons: folder, image, audio, video, document, code, archive, other.

Marks of version control are letters behind a name, drawn with `MarkLetter`, and the name has the colour of its letter: `M`, `A`, `R`, `U`, `!`, and a dot for a folder with changes in it. Their colours come from `palette.mark` and have the contrast of text on every row. Jade is not among them, since it stays with what is chosen or can be pressed.

Changed lines have a hint of green or red behind them, and the words that differ more of it: `palette.edited_line` and `palette.edited_word`. A `+` or `−` says the same without colour. Text on them goes through `palette.readable_on`, since the colours of code are made for the sheet.

Lines in the graph of a history have the colours of the veins, which tell where commits are known: jade for what is checked out, coral for other branches here, azure for `origin`, orchid for other servers. Where lines meet, the first of these goes on. Lines without a name are amber or orchid, and a second line of the same kind is paler. Names have the colour of their line, and tags are amber. What is checked out is filled, the others are tinted with an edge, and an icon tells the kind as well. Measures and curves are those of VS Code: 11 px from line to line, 1 px thick, and round corners. A merge has a small dot in a ring, and the commit that is checked out is a thick ring. No line separates the commits. What a row has no room for is in a card on the right, once the pointer rests on it.

## Themes

Strata is the look of Onyx, but the user may choose another. The settings (Ctrl+comma) offer the system's colours, the built-in themes, and every installed GTK, KDE and Qt theme. Icons are chosen separately. How this works is in [0006](../decisions/0006-system-themes.md).

For a view this means:

- Any colour may change at any time. Take it from `cx.strata().palette()` on every render and do not store it.
- Do not assume dark or light, bluish greys, or that `raised` differs visibly from `sheet`. Add a hairline where an edge matters.
- Show files with `FileIcon`, which uses the chosen pack.
- Strata is dark whatever the system prefers. Who wants light and dark by the system chooses "System".
- To add a built-in theme, add a variant and a few colours in `built_in.rs`. One that has to match its original, like the GitHub themes, is a full palette beside `palette/strata.rs`.

## Type, space and shape

- Interface text uses the system font. Sizes and dates use tabular figures so columns line up. Code uses a monospace font.
- Spacing follows a 4 px grid. Row heights are 24 (compact), 28 (default) and 36 px (comfortable). In the sidebar, lists of git always have rows of 24 px and small words, which the user called good.
- Everything that is sized by letters follows `text::BASE`, 15 px. Words in lists and on buttons are `text_sm`, about 13 px. Small ones are `text::SMALL`, 12 px, and never `text_xs`, which would be hard to read.
- Corners: 8 px for controls and menus, 10 px for panels, 14 px for cards and dialogs. Nested corners are smaller than their parent's.
- **Buttons** are made with `icon_button` and `word_button`, never with the Kit's own `Button::new`, whose boxes are too small for our letters. `cargo xtask rules` refuses it. `Room` says where the button is, which decides its size: `Row` 24 px, in rows, tabs and status bars; `Bar` 28 px, in toolbars, headers and cards; `Open` 32 px, in dialogs and on its own. The words have 8, 12 or 16 px beside them. A button is switched off with `available(false)`.
- **The hand** as the pointer means that one click acts: buttons, tabs, places, steps of a path, and rows that open something. Rows that are only chosen, such as files in a folder or in the trash, keep the arrow, and so does what is switched off.
- **Menus** are filled with `MenuCommands` (`command`, `risky_command`, `switch`), never with the Kit's own rows. Every row has an icon, and red is only for what cannot be taken back.
- **Whatever scrolls gets a `scroll_fade`**, in the colour of the surface below it. What scrolls without a `ScrollHandle`, like the text editor and the terminal, uses `edge_fade` and says how far it goes on.
- **The sidebar beside the files** lies on the sheet of its tab, behind a hairline. It is 340 px wide, can be dragged from 290 to 900, and always leaves 280 px to the files. Its tabs are `PageTabs`, as in the properties dialog, and only icons where there is no room for words.
- **What is in the sidebar keeps 8 px on the left and none on the right**, where the gap before the panes is the same space.
- **Hovering on `layer.base`** uses `hover_on_base`. `palette.hover` is made for sheets and cannot be seen there in the light theme.
- Icons come from one set at one stroke weight. The [logos](../../assets/brand/README.md) are the exception: `logo` draws one that stands alone, with the crystal of Geode in the accent colour. Among icons, `Logo` goes wherever an `IconName` goes.

## Motion

Use the tokens in `onyx_ui::tokens::motion` (fast 120 ms, normal 200 ms, slow 300 ms), never a literal duration. `onyx_ui::Glide` moves a value to a target, also when the target changes halfway, and `onyx_ui::Hover` fades a highlight.

In use: tabs making room, panes opening and closing, the preview of a drop, the sidebar, dialogs, and the way between Onyx and Geode: the sidebars slide, with the explorer on the left, and the one that leaves shrinks and fades (`shell/shrunk.rs`), while the panes fade out and in. Planned: the preview opening from the selected item.

- **The wheel scrolls smoothly everywhere.** `onyx_ui::smooth_wheel`, the first child of the root of the window, catches each notch and hands it on in small parts, one in each frame. Whatever scrolls needs to do nothing for it. Touchpads, the scrollbar and keys act at once. A touchpad that is swiped fast scrolls up to three times as far as the fingers go (`wheel/touchpad.rs`), and the content runs out afterwards (`wheel/coast.rs`), only on Linux, since the other systems do both themselves. A click or a key stops what still moves.
- What follows the pointer, such as an edge being dragged, does not glide. It would lag behind the hand.
- Movements gather speed. A curve that starts at full speed looks like a jump.
- What appears has its final size and slides or fades in. Growing it squeezes text and unfolds columns on the way.
- A frame has about 3.5 ms for layout and painting, because the screen may refresh 144 times a second. Embed what does not change with `.cached(…)`, and never call `notify` for a new width alone. What repeats many times, such as a row, places its content by hand instead of nesting boxes.

- Never delay input for an animation. Any new input finishes the current one at once.
- Do not animate rows during scrolling or first load.
- Respect the system's reduced-motion setting by switching to simple fades or none.

## States every view needs

Loading (after 150 ms, so quick loads do not flash) · empty · filtered to nothing · no permission · missing · failed with a next step. An empty folder offers actions; an error says what happened and what can be done.

## Words

Plain, specific and short. "Move 3 items to trash", not "Confirm". Buttons say what they do. Errors name the file. Use "folder" and "trash" everywhere in the interface.

## Accessibility

- Every action works from the keyboard, with a visible focus ring.
- Text contrast is at least 4.5:1, and 3:1 for large text and icons. Unit tests check the built-in themes, and that random system colours are corrected until they pass.
- Each custom control sets a role, name and state for screen readers.
- Selection, errors and veins always have a second cue besides colour.

## In code

- Views use tokens from `onyx-ui`, never literal colours or durations.
- `onyx-ui` wraps a GPUI Kit component only when Onyx needs a different look or behaviour. Otherwise use the Kit component directly.
- Settings are laid out with `SettingsGroup` and `SettingsRow`: the name at the left, its control at the right. `Segments` is for a choice between a few options, the Kit's `Switch` for on and off. Changes act at once, so there is no button to confirm them.
- Every slice describes its keys in a `shortcuts()` function, made of `Shortcut`s. The settings show them as `KeyCaps`, taken from the bindings in use. A test in `app/onyx/src/settings/tests.rs` fails when a command with a key is missing.
- The gallery (`cargo run -p onyx-ui --example gallery --features test-support`) shows every shared component in both themes and all densities. A new shared component is added there in the same change.

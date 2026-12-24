# Design system: Strata

Onyx is a banded stone: dark layers with thin, bright veins. The interface borrows that structure. Surfaces are layers with clear depth, and colour appears as thin veins that mean something.

This is a proposed direction. M0 builds a component gallery so it can be judged on screen before M1 depends on it.

## Principles

1. **Files are the brightest thing on screen.** Chrome is quiet; names, thumbnails and previews have the contrast.
2. **Colour carries information.** The vein colour tells you the place or the kind. It is never decoration, and never the only signal.
3. **Depth shows order.** A higher layer is nearer and temporary. The same kind of thing always sits on the same layer.
4. **Motion explains.** Things move from where they were to where they are. Nothing moves just to be noticed.
5. **Dense when asked.** Three densities, so both a laptop trackpad and a large monitor feel right.

## Layout

```text
┌────────────┬──────────────────────────────────────────┬──────────────┐
│ ◆ Onyx     │ ▔▔ Projects ▔▔ │ Downloads  │  +          │  ─  □  ×     │
│            ├──────────────────────────────────────────┴──────────────┤
│ PLACES     │ ‹ › ↑   Home / projects / onyx            ⌕   ▤ ▦       │
│  Home      ├──────────────────────────────────────────┬──────────────┤
│ ▎Projects  │ Name               Size      Modified    │              │
│  Downloads │ ▸ foundation         —       Today       │   preview    │
│            │ ▸ slices             —       Today       │              │
│ VOLUMES    │   Cargo.toml       2.1 KB    Yesterday   │ ──────────── │
│  System    │   AGENTS.md        4.0 KB    Today       │ Cargo.toml   │
│  ▓▓▓▓▓░ 82%│                                          │ TOML, 2.1 KB │
│  USB drive │                                          │              │
│            ├──────────────────────────────────────────┴──────────────┤
│            │ 4 items, 1 selected          Copying 3 of 12   ▓▓▓░ 61% │
└────────────┴─────────────────────────────────────────────────────────┘
```

## Layers

| Token | Holds |
| --- | --- |
| `layer.base` | window, sidebar |
| `layer.sheet` | file area, preview |
| `layer.raised` | cards, toolbars, inline rename |
| `layer.float` | menus, popovers, palette, dialogs |

Dark theme layers get lighter as they rise. Light theme layers stay near white and separate with a hairline and a soft shadow. Greys lean slightly warm, so neither theme feels like a default terminal.

## Veins

A vein is a 2 to 3 px band of saturated colour. It appears in exactly four roles:

- the active tab and the current place, in the colour of that place
- volume capacity
- job progress
- the edge of a drop target

Pinned places have their own colour, which users can change. Following it from the sidebar to the tab makes it easy to tell several open tabs apart.

File kinds use a separate, calmer set of hues on their icons: folder, image, audio, video, document, code, archive, other.

## Type, space and shape

- Interface text uses the system font. Sizes and dates use tabular figures so columns line up. Code uses a monospace font.
- Spacing follows a 4 px grid. Row heights are 24 (compact), 32 (default) and 40 px (comfortable).
- Corners: 6 px for controls, 10 px for panels, 14 px for floating surfaces. Nested corners are smaller than their parent's.
- Icons come from one set at one stroke weight.

## Motion

Use the GPUI Kit motion tokens (fast 120 ms, normal 180 ms, slow 280 ms) and springs. Good places for motion are tabs reordering, the preview opening from the selected item, items settling after a sort, and a drag stack collecting several files.

- Never delay input for an animation. Any new input finishes the current one at once.
- Do not animate rows during scrolling or first load.
- Respect the system's reduced-motion setting by switching to simple fades or none.

## States every view needs

Loading (after 150 ms, so quick loads do not flash) · empty · filtered to nothing · no permission · missing · failed with a next step. An empty folder offers actions; an error says what happened and what can be done.

## Words

Plain, specific and short. "Move 3 items to trash", not "Confirm". Buttons say what they do. Errors name the file. Use "folder" and "trash" everywhere in the interface.

## Accessibility

- Every action works from the keyboard, with a visible focus ring.
- Text contrast is at least 4.5:1, and 3:1 for large text and icons. A unit test checks the theme tokens.
- Each custom control sets a role, name and state for screen readers.
- Selection, errors and veins always have a second cue besides colour.

## In code

- Views use tokens from `onyx-ui`, never literal colours or durations.
- `onyx-ui` wraps a GPUI Kit component only when Onyx needs a different look or behaviour. Otherwise use the Kit component directly.
- The gallery (`cargo run -p onyx-ui --example gallery`) shows every shared component in both themes and all densities. A new shared component is added there in the same change.

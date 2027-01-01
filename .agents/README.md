# .agents: the project's working knowledge

Everything an agent or a new contributor needs to continue the work without asking what happened before. It is plain Markdown, written for people first.

## Layout

| Folder | Answers | Changes |
| --- | --- | --- |
| [state/](state/) | Where are we, what is next, where is it, what surprised us? | Every session |
| [plans/](plans/) | In what order do we build, and what does "done" mean? | Every milestone |
| [product/](product/) | What are we building, and for whom? | When scope changes |
| [architecture/](architecture/) | How is it put together, and which rules hold? | When the design changes |
| [decisions/](decisions/) | Why this and not the alternative? | Added to, not rewritten |
| [guides/](guides/) | How do I do this job here? | When practice changes |
| [templates/](templates/) | What shape does a new document take? | Rarely |

## Index

- **State:** [progress](state/progress.md) · [upcoming](state/upcoming.md) · [project map](state/project-map.md) · [memory](state/memory.md)
- **Plans:** [roadmap](plans/roadmap.md) · [M0 foundation](plans/m0-foundation.md) · [M1 browse](plans/m1-browse.md) · [M2 transfer](plans/m2-transfer.md) · [M3 workspace tools](plans/m3-workspace-tools.md) · [M4 git](plans/m4-git.md) · [M8 archives](plans/m8-archives.md) · [M11 guests in a talk](plans/m11-guests.md) · [M12 a PDF for many hands](plans/m12-shared-pdf.md) · [M13 a small browser](plans/m13-browser.md)
- **Product:** [vision](product/vision.md) · [features](product/features.md)
- **Architecture:** [overview](architecture/overview.md) · [slices](architecture/slices.md) · [domain types](architecture/domain-types.md) · [data safety](architecture/data-safety.md) · [concurrency](architecture/concurrency.md) · [platform](architecture/platform.md) · [design system](architecture/design-system.md)
- **Decisions:** [log](decisions/README.md)
- **Guides:** [coding standards](guides/coding-standards.md) · [testing](guides/testing.md) · [adding a slice](guides/adding-a-slice.md) · [maintenance](guides/maintenance.md)
- **Templates:** [plan](templates/plan.md) · [decision](templates/decision.md)

## One home for each fact

Documents rot when the same fact lives in two places. Link instead of copying.

| Fact | Its only home |
| --- | --- |
| Feature status and milestone | `product/features.md` |
| What happened, by date | `state/progress.md` |
| Order of the next tasks | `state/upcoming.md` |
| Which file or crate holds what | `state/project-map.md` |
| Dependency versions | root `Cargo.toml` |
| Lint settings | root `Cargo.toml`, `clippy.toml`, `rustfmt.toml` |
| Why a choice was made | `decisions/` |

When code and a document disagree, find out which is wrong and fix it in the same change.

## Upkeep

- Write dates as `YYYY-MM-DD`, never "yesterday" or "recently".
- Mark a claim you have not checked as **unverified**, and say how to check it.
- Keep `progress.md` to the current milestone. When a milestone closes, reduce its log to one summary entry.
- Delete a `memory.md` entry once it stops being true.
- Plan one milestone ahead in detail. Later ones stay as roadmap entries until they are close.

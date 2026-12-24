# Project map

Where things are **today**. The intended layout is in the [overview](../architecture/overview.md#folders). Update this when files appear, move or go.

```text
onyx/
├── AGENTS.md            guide for agents, read first
├── CLAUDE.md            symlink to AGENTS.md
├── LICENSE              MIT
├── .gitignore
├── .githooks/           commit-msg: enforces the git rules
├── .claude/             settings.json: no automatic commit attribution
└── .agents/
    ├── README.md        index and upkeep rules
    ├── state/           progress, upcoming, project map, memory
    ├── plans/           roadmap, detailed plans for M0 and M1
    ├── product/         vision, feature catalogue
    ├── architecture/    overview, slices, types, safety, threads, platform, design
    ├── decisions/       numbered decision records, open questions
    ├── guides/          coding, testing, adding a slice, maintenance
    └── templates/       plan, decision
```

## Crates

None yet. When they exist, list one line for each:

| Crate | Path | Holds | Key files |
| --- | --- | --- | --- |

## Finding things

| Looking for | Go to |
| --- | --- |
| What a feature ID means | [features](../product/features.md) |
| Which crate should own new code | [overview](../architecture/overview.md#what-each-layer-may-do) |
| Why something is the way it is | [decisions](../decisions/README.md) |

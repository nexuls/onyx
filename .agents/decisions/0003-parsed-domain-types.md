# 0003: Parsed domain types at every boundary

- **Status:** Accepted
- **Date:** 2026-12-24

## Context

The user asked for "Parse, Don't Validate" and for illegal states to be unrepresentable. In a file manager, a mix-up between two paths or a missed check can destroy data.

## Decision

Raw input becomes a domain type once, where it enters. Logic crates accept only domain types. States are enums that carry their own data. Dangerous operations need a value that can only come from the user's confirmation.

Details and examples are in [domain types](../architecture/domain-types.md).

## Consequences

- Whole groups of tests and checks disappear, because the bad case cannot be built.
- Adding an enum variant produces a compile error wherever it must be handled.
- There is more type code up front, and conversions at the edges.
- Types cannot promise anything about the disk, which changes at any time. Execution still handles every OS error.

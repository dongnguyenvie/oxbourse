# 0001 Record architecture decisions

- Status: accepted
- Date: 2026-12-09
- Spec: OSS-5

## Context

Oxbourse is open source and built by several agents and contributors over time. The spec holds the
rules, but not why a rule was chosen over its alternatives; without that, a later contributor either
repeats the debate or undoes a decision without knowing what it protected.

## Decision

We keep architecture decisions as ADRs in `docs/adr/NNNN-title.md`, with context, decision,
consequences and status, starting from `docs/adr/template.md`. The spec's decision rows (EXC-90..98)
link each ADR. Numbers are never reused; a changed decision is a new ADR that supersedes the old one.

## Consequences

- The reasons behind a decision are in the repo, next to the rule, and are reviewed in the same pull request.
- A decision costs one short file; trivial or reversible choices do not need an ADR.
- The spec stays the single place for the rule (ENG-531, ENG-536); an ADR cites rule IDs and does not restate them.

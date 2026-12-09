---
title: {{fullTitle}}
id: {{id}}
kind: plan
priority: {{priority}}
owner: {{owner}}
specs: {{specs}}
mode: coordinated
planBranch:
created: {{created}}
order: {{order}}
---

# {{id}} {{title}}

## Overview

<!-- Two or three sentences: what changes for users, and why now. -->

## Spec

<!-- The rules this plan implements, with links. Behaviour not specified yet is specified in phase 1. -->

## Design

<!-- Modules, models, operations, screens; which generators run. When several designs are real,
     2–3 options with trade-offs and the one chosen. Link the architecture docs, do not repeat them. -->

## Sizing

<!-- Size first, then the phases: list the units of work (modules, screens, operations, docs) with a
     rough size each; one phase = one unit a worker finishes in one sitting (one module or one
     vertical slice, not two). The phase count follows from this list, not from a fixed number. Note
     which units can run in parallel (waves of 3–4 workers) and which phase builds the generators and
     checks the others use. -->

## Decisions

<!-- Scope and design calls the owner confirmed before dispatch, then every mid-run decision
     (`pnpm task decide {{id}} "…"`). Workers re-read this after merging the plan branch. -->

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-

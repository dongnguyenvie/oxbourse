---
title: OXB-1 Strip the boilerplate demo and rename to Oxbourse
id: OXB-1
kind: plan
priority: P0
owner:
specs: [EXC-2, EXC-4, ENG-561]
mode: coordinated
planBranch:
created: 2026-12-09
order: 1
---

# OXB-1 Strip the boilerplate demo and rename to Oxbourse

## Overview

Remove the demo modules (chats, photos, safety, moderation, subscriptions), the mobile app and the sign-in providers not kept, and finish the rename to Oxbourse (docs/new-project.md §3.3-3.11). The spec folder, task prefix and product lines were renamed by hand on master before this plan.

## Spec

Spec: `apps/specs/specs/oxbourse/` — EXC-2, EXC-4, ENG-561 and the rules each phase lists.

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

- Decisions from the owner intake: names oxbourse / Oxbourse / OXB; apps rust-api + web (member area and admin console); mobile app and `subscriptions` removed; demo modules chats, photos, safety, moderation removed; sign-in email OTP + Google; locales EN default + VI, product time zone UTC; deploy single for dev, cluster-ready (EXC-25); fresh history.

## Phases

<!-- Filled by `pnpm task phase`; one `test` phase last, blocked by all others. -->

| Phase | Title | Area | Model | Brainstorm | Blocked by |
|---|---|---|---|---|---|
| [OXB-1.1](./phase-01-rename-identity-package-containers-env-examples) | Rename identity: package, containers, env examples, API identity, rb_ crate prefix to oxb_ | infra | sonnet | no | — |
| [OXB-1.2](./phase-02-delete-apps-mobile-and-its-scripts) | Delete apps/mobile and its scripts, gates and config | infra | sonnet | no | — |
| [OXB-1.3](./phase-03-api-remove-demo-modules-storeverify-and) | API: remove demo modules, storeverify and imageproc, rebind ports to no-ops | rust | opus | no | OXB-1.1 |
| [OXB-1.4](./phase-04-api-trim-sign-in-to-email) | API: trim sign-in to email OTP and Google | rust | sonnet | no | OXB-1.3 |
| [OXB-1.5](./phase-05-database-fold-migrations-into-one-new) | Database: fold migrations into one new baseline | rust | sonnet | no | OXB-1.3, OXB-1.4 |
| [OXB-1.6](./phase-06-contract-and-web-regenerate-openapi-and) | Contract and web: regenerate openapi and Orval, strip demo features and pages | web | sonnet | no | OXB-1.5, OXB-1.2 |
| [OXB-1.7](./phase-07-spec-and-docs-withdraw-removed-rules) | Spec and docs: withdraw removed rules, rewrite principles and module map, strip-terms | spec | sonnet | no | OXB-1.3 |
| [OXB-1.8](./phase-08-test-full-gates-and-check-strip) | Test: full gates and check:strip on the plan branch | test | sonnet | no | OXB-1.1, OXB-1.2, OXB-1.3, OXB-1.4, OXB-1.5, OXB-1.6, OXB-1.7 |
<!-- phases:end -->

## Success criteria

- [ ] <!-- observable result, rule IDs it proves -->

## Out of scope

-

## Open questions

-

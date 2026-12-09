---
title: Spec hub
description: Single source of truth for the Boilerplate product spec — business rules that the API, web and mobile apps are built against.
order: 0
---

# Boilerplate — spec hub

Boilerplate is a Go + TypeScript foundation (auth, users, admin, files, realtime,
notifications) with five demo modules: chats, photos, safety, moderation and
store subscriptions.

➡️ **[Boilerplate spec](/specs/boilerplate/_index)** — start here. Product in one
paragraph, glossary, the seven business-logic principles expanded into numbered
rules, spec conventions, shared constants and the API module map.

The [spec map](/specs/boilerplate/_index#spec-map) there lists every spec file with
its rule prefix and what it covers.

How to use it: a feature has a spec here **before** it is built. If the spec is
wrong, fix the spec in the same commit as the code. Product scope and decisions
live in `SUMMARY.md` at the repo root; tasks live in the repo, under
[Tasks](/specs/tasks/_index), with a board at [/tasks](/tasks).

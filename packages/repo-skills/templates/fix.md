---
title: {{fullTitle}}
id: {{id}}
kind: phase
plan: {{plan}}
status: todo
area: {{area}}
model: {{model}}
brainstorm: {{brainstorm}}
priority: {{priority}}
owner: {{owner}}
branch:
blocked_by: {{blockedBy}}
fixes: {{fixes}}
specs: {{specs}}
created: {{created}}
updated: {{created}}
order: {{order}}
---

# {{id}} {{title}}

Plan: [{{plan}}](./plan) · found by [{{fixes}}]({{fixesLink}})

## Bug

- Failing test: {{test}}
- Expected: {{expected}}
- Actual: {{actual}}

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for {{fixes}}.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only ({{fastChecks}}); {{fixes}} reruns the tests -->

## Notes

## Log

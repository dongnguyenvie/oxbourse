---
title: Tasks
description: Plans and their phases (worker tickets) as markdown files, managed by `pnpm task`; the board is /tasks.
order: 900
---

# Tasks

Work is planned and tracked here, in the repo, instead of in an issue tracker (ENG-538). The
board is the [Tasks page](/tasks); the terminal board is `pnpm task list`.

## Layout

```
tasks/
  rb-012-261027-1430-match-expiry/   a plan: number, created YYMMDD-HHMM, slug
    plan.md                          RB-12    overview, spec rules, design, phase list
    phase-01-api-schema.md           RB-12.1  one worker ticket
    phase-02-web-countdown.md        RB-12.2
```

The number comes first so folders sort by it; the timestamp keeps two folders from ever having the
same name, even when two workers create a plan at the same time (ENG-539).

## Fields and commands

Each phase has `area`, `model`, `brainstorm`, `priority`, `owner`, `blocked_by` and `status`; a fix
phase also names the test phase it `fixes`, and a test phase that ran and created fix phases has
`rerun: yes`; a plan's status is derived from its phases
([ENG-538](/specs/boilerplate/engineering#workflow)). Each file ends with a `## Log` that
`pnpm task` appends to on every status change. `pnpm task --help` lists the commands (`new`,
`phase`, `fix`, `list`, `next`, `worktree`, `prompt`, `show`, `path`, `start`, `status`, `done`,
`set`, `check`, `renumber`) and the configured areas and models.

Implementation phases run only fast checks; the plan's last phase (`area: test`) writes and runs
the tests and turns each bug it finds into a fix phase with `pnpm task fix`. Agents use the
`task-plan`, `task-run` and `task-coordinate` skills (`packages/repo-skills`, linked by
`pnpm skills:link`); a coordinated plan runs on a plan branch with one worktree per phase
([ENG-539](/specs/boilerplate/engineering#workflow)).

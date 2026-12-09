---
name: task-run
description: Work one in-repo task phase (ABC-12.1, managed by `pnpm task`): pick it up, brainstorm or skip, follow its file, keep status current, commit with its id, close it, sync. Also for the board and status changes. Use when asked to do, continue, finish, block or check a task ("làm task", "nhận task", "xong task", "task nào đang mở", "what's next").
---

# task-run: one phase from pick-up to sync

The phase file is the ticket, its frontmatter the state, its `## Log` the history. Change state only
through `pnpm task`; edit the body by hand. `ABC` is the project prefix (`pnpm task --help`). The
agent guide (`CLAUDE.md`, `AGENTS.md`) has the workflow, gates, commit format and sync command.

**Started from a brief** (`You are the worker for ABC-12.1 …`): follow its steps in order, in the
folder it names; this skill is only their reference. With an Orca preamble, also meet Orca's worker
obligations (`ask`, one `worker_done`).

## Find work

```sh
pnpm task next [--plan ABC-12] [--area api] [--model sonnet]   # ready phases, highest priority first
pnpm task list                                                 # the board
pnpm task show ABC-12.1
```

Without an id from the user, take the first phase `next` prints and say which one.

## Start

Two modes; a brief says which. **Solo**: bring the branch up to date and sync as the agent guide
says. **Coordinated** (a phase branch `task/abc-12-1` made from a plan branch `plan/abc-12`): never
push, sync or rebase; to take newer plan work, `git merge plan/abc-12` (`origin/plan/abc-12` when
it is pushed), because a rebase flattens the plan's merges into your branch. Where this skill says
"sync", a coordinated worker commits and replies instead.

Next to other workers, take your own checkout:
`pnpm task worktree ABC-12.1 --setup` and work in the folder it prints (from a plan branch,
`--setup --start` also starts the phase). Then `pnpm task start ABC-12.1` (in-progress, owner,
branch; a no-op when already yours; refuses a phase another owner has, `--force` takes over).

Read the phase file and its plan. If you run on a smaller model than the phase's `model`, say so
first. *Files owned* is your boundary: anything else is minimal additive wiring or a note in *Notes*.

## Brainstorm or skip

`brainstorm: yes`: before any code, write 2–3 options, trade-offs, the choice and why in
*Brainstorm*; ask the user only for a product decision. `no`: skip it.

## Do

Follow the project workflow and the phase *Steps*; tick *Acceptance* and *Gates*, put decisions in
*Notes*. Implementation and fix phases: fast checks only, the area's whole gate command (the brief
names it; a subset is not the gates), no tests, build, dev server or e2e. Test and fix phases: the
brief and the fix file carry the procedure (bugs in implementation code become `pnpm task fix`
phases; the test phase reruns what failed once they are done). A failure caused by the environment
(a missing generated file, a service not running) is not a bug: rebuild it (`worktreeSetup`, the
project's generate step) and rerun.

A question only the coordinator can answer: ask it (Orca `ask`, or block with a note) instead of
guessing; a convention you agree on is the coordinator's to record (`pnpm task decide`).

Commit in the project's format with the task id on its own line, the phase file with the code.

## Block or hand back

```sh
pnpm task status ABC-12.1 blocked --note "<what is needed>"
pnpm task status ABC-12.1 review --note "<what needs a look>"
```

Commit and sync, then tell the user what is needed.

## Finish

1. Coordinated: read any coordinator message, `git merge <plan branch>`, re-read the plan's
   *Decisions*, and run the gates again on the merged tree.
2. *Gates* pass and `pnpm task check` passes.
3. Everything in the ticket is done: `pnpm task done ABC-12.1 --note "<what shipped>"` (add
   `--tokens <n>` when your tool shows them), commit the phase file, sync. Anything left, however
   small: `pnpm task status ABC-12.1 blocked --note "<what is left>"` instead; never close a phase
   with work left.

New plans and phases: `task-plan`. A whole plan with workers: `task-coordinate`. Everything else:
`pnpm task --help`.

---
name: task-plan
description: Plan work as an in-repo task (a plan plus worker-sized phases, markdown managed by `pnpm task`) instead of a Linear or GitHub issue. Use when asked to plan, break down, scope or ticket a feature, fix or refactor ("lên plan", "chia task", "tạo ticket", "plan this", "break this down"). Plans only; never implements.
---

# task-plan: turn a request into a plan and worker-sized phases

A **plan** is `<tasksDir>/<p>-NNN-YYMMDD-HHMM-slug/plan.md`, id `ABC-12`; a **phase** is one worker
ticket beside it, `phase-NN-slug.md`, id `ABC-12.1`. Prefix and folder are in
`packages/repo-skills/tasks.config.json` (`pnpm task --help` prints them). Create, move and renumber
only through `pnpm task`; write the bodies by hand. Do not implement anything: the output is task
files, committed, plus a short summary.

**Speed first**: implementation phases run fast checks only (the area's gate command, no tests,
build, dev server or e2e); test phases run the tests, and each bug they find becomes a fix phase.

## 0. Small fix? No plan

One bug or one small change with a known file and a way to check it (a failing test, a gate, a
command) is not a plan. Write one phase (`pnpm task fix <test phase> …` when a test phase found it,
or a one-phase plan) with the exact file, test and expected result, model `fixModel` (the cheapest),
and hand it to a subagent at once (`task-run`, or `task-coordinate` in `subagent` mode). Raise the
model only when the fix needs a design choice.

## 1. Understand, and confirm the scope

Read the agent guide (`CLAUDE.md`, `AGENTS.md`), then only what the request touches:

1. The spec sections involved: collect rule IDs; unspecified behaviour becomes a spec phase first.
2. The engineering rules, architecture docs and code the change extends; which generators apply.
3. `pnpm task list --all`: extend an existing plan instead of duplicating it.

Then write the **scope in one or two lines** (what stays, what goes, where the code lives, what is
replaced) and ask the user to confirm it whenever it is not explicit in the request: a wrong scope
costs every worker of the run. Ask only what spec, code and docs cannot answer; the rest goes under
*Open questions*. When several designs are real, put 2–3 approaches with trade-offs in *Design* and
pick one (ask for product calls). The confirmed scope and calls go in *Decisions*.

## 2. Create the plan

```sh
pnpm task new "<title in English>" --priority P1 --specs <rule ids, comma-separated>
```

Fill every template section; the CLI fills *Phases*. Plans of one run that share an integration
branch: `pnpm task set ABC-13 planBranch=plan/abc-12`. A plan that syncs to the default branch
instead of a plan branch: `mode=solo`.

## 3. Size first, then split

Fill *Sizing* before adding phases: the units of work (modules, screens, operations, documents)
with a rough size each. **The phase count follows from that list**, not from a fixed number.

- **One phase = one unit a worker finishes in one sitting**: one module, one screen group, one
  vertical slice. Two modules in one phase (auth + users, wallet + ledger) is two
  phases; splitting lets the smaller one drop to a cheaper model.
- **Not smaller than that**: every phase pays a fixed cost (the worker reads the guide, the plan
  and the code around it; setup; a merge and the after-merge gates by the coordinator). A phase
  that is a few lines is a fix or a step of a neighbour, not its own phase.
- **One area per phase** (`--area`); it passes its gates alone.
- **Disjoint files** for phases that can run in parallel. Prefer per-owner files (one registration
  file per module) to one list several phases append to; a shared root file (scripts, lockfile)
  names its owner phase (`pnpm task check` warns on overlaps).
- **Order by dependency** with `--blocked-by`; phases without a blocker run in parallel. Waves are
  3–4 workers; deeper than three or four sequential waves means the split is wrong.
- **Guard rails first**: when the plan starts a new stack or a new kind of module, the first phase
  delivers its skeleton **and** its generators and check scripts; the module phases then start from
  `pnpm gen` and are checked from the first commit.
- **Wiring has an owner**: when parallel phases leave stubs for each other, the later phase owns the
  wiring, or one cheap "wire" phase follows the wave.
- **Integration early**: after the client or cross-module phases, one integration phase (boot,
  seed, one smoke per app) before docs and cutover; the final test phase then finds less.
- **Replacing a stack**: keep the old contract frozen (a schema snapshot) until the last client
  phase, or the clients' gates stay red for the whole run.
- **Test phases**: one per plan, last, blocked by its implementation phases; it lists the behaviours
  to cover (rule IDs) and the commands. Bugs it finds become fix phases (`pnpm task fix`).

**When to start another plan**: a separate goal, or a part that does not share the integration
branch or the review. Not because of a phase count: a large effort is one plan with many phases, or
several plans on one `planBranch`.

```sh
pnpm task phase ABC-12 "API: export endpoint" --area api --blocked-by ABC-12.1
pnpm task phase ABC-12 "Web: export button" --area web --model haiku --blocked-by ABC-12.2
pnpm task phase ABC-12 "Tests: CSV export" --area test --blocked-by ABC-12.2,ABC-12.3
```

**Brainstorm** (`--brainstorm yes|no`, default `no`): `yes` only when the worker must choose (no
exact rule, several designs, a new pattern, a risky migration). A decision you can make now goes into
the phase instead.

**Model** (`--model`, default in the config): the cheapest that can do the phase from its file alone.

| Model | Use for |
|---|---|
| `opus` | Spec writing and gaps, `brainstorm: yes`, skeletons, cross-module ports and wiring, auth, money, live-data migrations, concurrency, hard debugging |
| `sonnet` | The default: one module from a generator and a clear design, features and screens, the test phase |
| `haiku` | Exact steps: fix phases with a file and a test, docs and spec rewording, i18n keys, renames, a pattern copied with no decisions |

Fill every section of each phase file; exact paths, steps and the gate command let a cheaper model do
it. Do not grow a queued phase later by adding work to its *Notes*: new work is a new phase.

## 4. Check and claim

```sh
pnpm task check
git add <tasksDir> && git commit -m "tasks: plan <title>" -m "ABC-12"
```

Commit the plan alone, before any code, and sync it so the number is claimed. If `pnpm task check`
then reports a duplicate number, run the `renumber` it prints, commit, sync again.

## 5. Report

The plan id and path, the scope line, the phases (id, area, model, brainstorm, blocked by), the waves,
the open questions. To implement: `task-coordinate` (whole plan) or `task-run` (one phase). After a
run, `pnpm task stats --plan ABC-12` shows time, tokens and fix phases by model and area: use it to
size the next plan.

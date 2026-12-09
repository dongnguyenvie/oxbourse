---
name: task-coordinate
description: Run a planned task (ABC-12) to the end by handing its phases to fresh workers (subagents, Orca workers, terminal agents or yourself) in waves, one git worktree per phase, merging into one plan branch. Use when asked to implement, run or finish a whole plan or several phases ("làm hết plan", "chạy OXB-12", "điều phối", "run the plan").
---

# task-coordinate: phases to workers, waves to the end

You coordinate; workers implement. `ABC` is the project prefix (`pnpm task --help`).

## Rules

- **Briefs come from `pnpm task prompt <id>`**, never hand-written; pass it as the worker's whole
  prompt. It carries the toolchain, plan branch, mode and gate command from config and the plan;
  run notes go in a file passed with `--append`, not pasted by hand.
- **Read replies, not transcripts.** Read state from `pnpm task show` / `list` after merging; read
  diffs and logs only when a merge conflicts or a gate fails.
- **One worker per phase**, each in its own worktree and branch (`task/abc-12-1`). Only you merge,
  only into the plan branch. Never commit on the default branch.
- **Merge, never rebase**, on both sides: a worker takes newer plan work with
  `git merge <plan branch>` (its brief says so), you take the default branch with `git merge`.
- **Model** comes from the phase (`model`); do not upgrade it. Fix phases default to the cheapest.
- **Decisions are written, then broadcast.** A call made mid-run (scope, location, convention):
  `pnpm task decide ABC-12 "<decision>"`, commit, and send it to every open worker it lists. A
  convention agreed with one worker is a decision too.
- **Follow-ups go through the CLI**: `pnpm task note ABC-12.5 "<follow-up>" --from ABC-12.2` for a
  phase not started; work for a phase that has run, or that would grow a phase past its title, is a
  new phase or `pnpm task fix`. A follow-up that reaches a worker after it finished becomes a fix.
- Do not re-plan mid-run. **Add no phases while a test worker is out** (phase numbers would
  collide).

## Runner (once per run)

How workers run; not the plan's `mode` (coordinated or solo), which says where work is merged.

| Runner | Use when | How one phase runs |
|---|---|---|
| `subagent` | Default in Claude Code | Agent tool, `model` = the phase's model, prompt = the brief; a wave's agents in parallel, in the background |
| `orca` | The user wants Orca | `orca orchestration worker-start --spec "<brief>" --worktree path:<dir> --agent claude --model <model>`; wait with the `orchestration` skill |
| `terminal` | Another tool or a person runs workers | Print each brief; wait for the user |
| `self` | 1–2 small phases | Do it yourself with `task-run`, in the worktree all the same |

**Waiting (Orca)**: heartbeats arrive in their own batches and an unacked batch hides newer mail.
Wait in a loop that acks heartbeat-only batches and returns on the first real message
(`worker_done`, `question`, `escalation`); never pipe the wait through `head` (it ends the wait).

## Run

```sh
git switch -c plan/abc-12               # the plan branch (planBranch of the plan), from the default branch
pnpm task next --plan ABC-12 --json     # the wave (--plan ABC-12,ABC-13 for plans sharing a branch)
```

Per phase in the wave (at most 3–4; never two that own the same files: `pnpm task check` warns):

```sh
pnpm task worktree ABC-12.1 --setup --start   # .worktrees/task-abc-12-1, setup, in progress (commits)
pnpm task prompt ABC-12.1 [--append notes.md] # the brief; the worker does not push
```

After **every** reply, done or blocked:

1. `git merge --no-ff task/abc-12-1` (a blocked branch merges too), then
   `pnpm task worktree ABC-12.1 --remove`, then `pnpm task check` (a duplicate phase number prints
   the `renumber` to run; commit it).
2. Conflict: keep both sides' intent; if unclear, `git merge --abort`, keep the worktree and tell the
   worker to `git merge <plan branch>`, resolve, commit, reply. Then merge again. Lockfile conflict:
   take the incoming branch's lockfile, install, and compare the gates with the worker's.
3. Run the area's gate command (`pnpm task prompt` names it) on the plan branch. A large gap from
   what the worker reported is usually stale generated state in your checkout: rebuild it (install,
   generate, the framework's prepare step) before suspecting the code. A real failure becomes a fix
   phase (`pnpm task fix <test phase> "<failure>" --area <area> --test "<gate>"`), never a silent edit.
4. Read the phase's *Notes*: copy each follow-up to the phase that owns it (`pnpm task note`), each
   new convention to `pnpm task decide`, each stub left for another phase to the wiring owner.
5. Blocked: `pnpm task show ABC-12.1`. Answer the note (commit) and dispatch again, or ask the user if
   it is a product decision. A worker that marked `done` with work left: reopen it as `blocked`.
6. Next wave: `pnpm task next --plan ABC-12 --json`.

**Scope change mid-run**: stop the affected workers (`worker-stop` / cancel the subagents), inspect
each worktree, `pnpm task worktree <id> --remove --force` for discarded work,
`pnpm task status <id> todo --note "<why>"`, `pnpm task decide` the new scope, rewrite the tickets,
dispatch again.

**Test phase**: same flow. Bugs it finds become fix phases and it ends `blocked`; after merging,
`next` lists the fix phases, then the test phase again once they are done (its brief says rerun only
what failed). Shared test services (a database, a mail catcher) run on their own names and ports;
the phase that starts them says who stops them.

**`next` empty, plan not done**: `pnpm task list --plan ABC-12`. A `blocked` phase: step 5. An
`in-progress` phase with no worker out: dispatch it again.

## Finish

When `pnpm task list --plan ABC-12` shows `done`: `pnpm task check`, the project's full gates once,
then push the plan branch and open one PR to the default branch (if it moved: merge it into the plan
branch, gates, push). Never the rebasing sync script: it drops the merges. Report phases done, fix
phases created, anything open, and `pnpm task stats --plan ABC-12`.

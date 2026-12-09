# @repo/repo-skills

Tasks in the repo instead of an issue tracker, and the agent skills that plan and run them. No
dependencies: plain Node ESM scripts, markdown templates and `SKILL.md` files. In this repo the rules
are engineering.md ENG-538 and ENG-539; the conventions are in `apps/specs/specs/tasks/_index.md`.

```
packages/repo-skills/
  tasks.config.json        prefix, folder, areas, models, branch, brief wording: the only project file
  scripts/task.mjs         `pnpm task` (`pnpm task --help`)
  scripts/lib/tasks.mjs    the model (parse, ids, derived plan status), shared by the commands
  scripts/link-skills.mjs  `pnpm skills:link`: symlinks skills/* into .claude/skills and .agents/skills
  templates/plan.md        a new plan.md
  templates/phase.md       a new phase file
  templates/fix.md         a fix phase, created by `pnpm task fix` from the test phase
  skills/task-plan/        request → plan + phases (brainstorm or skip, model per phase, test phase last)
  skills/task-run/         one phase: start → brainstorm or skip → do → done → sync
  skills/task-coordinate/  a whole plan: waves of workers (subagent, Orca, terminal or self), one
                           worktree per phase, merges into one plan branch
```

## Running a plan with workers

The `task-coordinate` skill (no Orca required), on a plan branch:

```sh
git switch -c plan/rb-12
pnpm task next --plan RB-12 --json             # this wave
pnpm task worktree RB-12.1 --setup --start     # .worktrees/task-rb-12-1 on branch task/rb-12-1
pnpm task prompt RB-12.1                       # the worker's whole brief (toolchain, plan branch, gate command)
# worker: a subagent (model from the phase), an Orca worker, a terminal agent, or you
git merge --no-ff task/rb-12-1 && pnpm task worktree RB-12.1 --remove && pnpm task check
```

Mid-run: `pnpm task decide RB-12 "<decision>"` (written in the plan, lists the open phases to tell),
`pnpm task note RB-12.3 "<follow-up>" --from RB-12.1`, `pnpm task set RB-12.2 title=…` (the plan's
phase table follows), `pnpm task table RB-12`. After a run, `pnpm task stats --plan RB-12` shows
phases, fix phases, time and tokens by model, area and plan, to size the next one.

It ends with one pull request from the plan branch. Rules and fields: ENG-538, ENG-539; commands:
`pnpm task --help`. The script never pushes, and commits only the task file `worktree --start`
changes.

## Using it in a new project

The package only assumes a pnpm workspace and Node 22+. To carry it over:

1. Copy `packages/repo-skills/` into the new repo (or start from this repo as the template).
2. Edit `tasks.config.json`: `prefix` (ids `ABC-12`, folders `abc-012-…`), `tasksDir`, `areas` (keep
   `test`), `models`, `defaultModel`, `fixModel` (fix phases, default the cheapest), `defaultBranch`;
   what a worker brief names: `agentGuide`, `commitFormat`, `gates` (one command per area, e.g.
   `{ "rust": "pnpm gates:rust" }`; `"*"` for the rest), `fastChecks` (fallback wording), `toolchain`
   (lines every brief starts with: versions, PATH hints, the generate step); `syncCommand`,
   `worktreeDir` (default `.worktrees`), `worktreeSetup` (commands `--setup` runs in a new worktree: a
   list, or `{ "*": [...], "<area>": [...] }`; include every generator runtime and tests need). Without
   a key the brief uses a neutral default. A plan's frontmatter may set `planBranch` (plans sharing one
   integration branch) and `mode` (`coordinated`, default, or `solo`).
3. Root `package.json` scripts:
   `"task": "node packages/repo-skills/scripts/task.mjs"`,
   `"skills:link": "node packages/repo-skills/scripts/link-skills.mjs"`; run `pnpm skills:link`
   (add it to the setup script). Gitignore `.claude/`, `.agents/` and the worktree folder, and add
   the worktree folder to the ignore list of any linter that walks the whole repo.
4. In the sync script, run `node packages/repo-skills/scripts/task.mjs check --ids` after the rebase
   and stop on failure; refuse `plan/*` branches (they end in a pull request).
5. Name the task folder, the commit trailer (`ABC-12.1`) and the three skills in the agent guide
   (`CLAUDE.md` / `AGENTS.md`). The skills read the project's workflow, gates and sync command from
   there, so they need no edits.
6. Board: the spec hub of the template repo (`apps/specs`) shows any corpus file with `kind: plan|phase` at
   `/tasks` (`src/core/tasks.ts`, `src/pages/tasks-page.tsx`, the `task-board` plugin in
   `vite.config.ts`). Without a hub, `pnpm task list` is the board.

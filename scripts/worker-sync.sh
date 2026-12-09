#!/usr/bin/env bash
# Rebase the current worker branch on the integration branch and push it there (ENG-537).
# The remote rejects non-fast-forward pushes, so workers on different machines take turns:
# a rejected push fetches, rebases and retries. After each rebase it stops on a duplicate plan number,
# a bad migration folder or a lockfile out of step with the package.json files.
#
#   scripts/worker-sync.sh            # origin/master
#   SYNC_REMOTE=github SYNC_BRANCH=main scripts/worker-sync.sh
set -euo pipefail

remote=${SYNC_REMOTE:-origin}
target=${SYNC_BRANCH:-master}
cd "$(git rev-parse --show-toplevel)"

branch=$(git branch --show-current)
if [ -z "$branch" ]; then
  echo "worker-sync: HEAD is detached; check out your worker branch" >&2
  exit 1
fi
if [ "$branch" = "$target" ]; then
  echo "worker-sync: run this from a worker branch, not $target" >&2
  exit 1
fi
case "$branch" in plan/*)
  # A coordinated plan branch holds --no-ff merges of its phases; a rebase would flatten them (ENG-539).
  echo "worker-sync: $branch is a plan branch; push it and open one pull request instead" >&2
  exit 1 ;;
esac
if [ -n "$(git status --porcelain)" ]; then
  echo "worker-sync: commit or stash your changes first" >&2
  exit 1
fi

for attempt in 1 2 3 4 5; do
  git fetch -q "$remote"
  git rebase "$remote/$target"
  # Two workers can create a plan with the same number at once (ENG-539): stop before pushing it.
  # What is already on $remote/$target keeps its number; check prints the renumber for the rest.
  if ! node packages/repo-skills/scripts/task.mjs check --ids --ref "$remote/$target"; then
    echo "worker-sync: run the renumber above, commit, and sync again" >&2
    exit 1
  fi
  # Two workers' migrations in the same second, or a bad name, only show up together (ENG-550).
  if ! pnpm --filter api check:migrations; then
    echo "worker-sync: rename your migration file above, commit, and sync again" >&2
    exit 1
  fi
  # A package.json changed without its lockfile breaks every other worker's frozen install (ENG-551).
  if ! pnpm check:lockfile; then
    echo "worker-sync: pnpm-lock.yaml does not match the package.json files; run pnpm install, commit, and sync again" >&2
    exit 1
  fi
  if git push -q "$remote" "HEAD:$target"; then
    git push -q -f "$remote" "HEAD:$branch"
    echo "worker-sync: $target is now at $(git rev-parse --short HEAD)"
    exit 0
  fi
  echo "worker-sync: $target moved, retrying ($attempt)..."
  sleep $((attempt * 2))
done

echo "worker-sync: could not push after 5 attempts" >&2
exit 1

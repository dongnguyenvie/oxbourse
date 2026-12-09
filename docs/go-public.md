# Go-public checklist

Run this list in order, once, before the repository changes from private to public (spec rule
OSS-11). Each box is ticked by the person doing the step, with the date and the commit it was
checked at, in the pull request that flips the visibility. Nothing here is automated, and
GitHub workflows stay `workflow_dispatch` only (SEC-7).

## Before the switch

- [ ] **Gates pass on `master`.** `pnpm gates:docs` passes, and the app gates in `CLAUDE.md`
      rule 11 pass for the apps that changed since the last check.
- [ ] **Secrets in the working tree are clean.** `gitleaks dir .` reports no leaks (SEC-3).
- [ ] **Secrets in the full history are clean.** `gitleaks git .` reports no leaks over every
      commit on every branch. A hit is a blocker: rotate the credential, then rewrite the history
      with the owner's approval before the switch (SEC-1..4).
- [ ] **Licence audit.** From `apps/rust-api`, `cargo deny check licenses` passes (OSS-11). Every
      copied third-party source is in `THIRD_PARTY.md` with its licence and commit (OSS-3).
- [ ] **No internal hostnames.** Search the tree and the history for internal host names, private
      domains and LAN addresses, and remove them. Replace them with placeholders in `.env.example`
      and the compose files (SEC-1).
- [ ] **Licence and notice.** `LICENSE` is Apache-2.0, `NOTICE` names the copyright holder, and
      every crate and package declares `license = "Apache-2.0"` (OSS-1).
- [ ] **README disclaimer.** The README states the education, self-hosting, testnet-only,
      jurisdiction and no-warranty points of OSS-2.
- [ ] **Changelog.** `CHANGELOG.md` has an entry for every user-visible change since the last
      release, under `Unreleased` or the version being tagged (OSS-9).

## At the switch

- [ ] **Security contact set.** `SECURITY.md` names the private reporting address, or GitHub's
      private vulnerability reporting is on and the file says so (SEC-6, OSS-11).
- [ ] **Secret scanning on.** GitHub secret scanning and push protection are enabled in the
      repository settings (SEC-8). This is only possible once the repository is public or on a
      plan that allows it.
- [ ] **Visibility changed.** The repository is set to public, and the first `gitleaks git .` run
      after the switch is clean.

## After the switch

- [ ] **Release tag.** The first release is tagged `vX.Y.Z` with its version from `0.1.0` upward,
      and its `CHANGELOG.md` section is dated (OSS-9).
- [ ] **Re-check the open items.** Any box left unticked is written in the pull request as a
      follow-up with its owner.

---
title: Security and no secrets
description: No credentials in the repo, secret scanning, signer isolation, step-up auth, workflow and dependency rules.
order: 41
prefixes: [SEC]
covers: 'Gitignore of secrets, env examples, gitleaks pre-commit, public test mnemonic, signer outside repo, SECURITY.md, GitHub workflows, secret scanning at go-public'
---

# Security and no secrets

| ID | Rule |
|---|---|
| SEC-1 | No credential is ever committed: `.gitignore` covers `.env`, `.env.*` (except `*.env.example` / `.env*.example`), `*.pem`, `*.key`, `*.p12`, `*.keystore`, `keystore/`, `*.mnemonic`, `mnemonic*.txt`, `secrets/`, `*.jwk`. |
| SEC-2 | Only `.env.example` files are committed, with fake values that cannot work (`changeme`, `0x000…`), never real tokens, even expired. |
| SEC-3 | `lefthook` pre-commit runs `gitleaks protect --staged` (`.gitleaks.toml`); a hit blocks the commit. `gitleaks dir .` and `gitleaks git .` are clean on every merge to `master`. |
| SEC-4 | Test seeds are only the public Anvil/Hardhat mnemonic (`test test … junk`), labelled in a comment as public and allowlisted by path in `.gitleaks.toml`; no other mnemonic or private key appears in the repo. |
| SEC-5 | Signing keys live only in an external signer or KMS (WAL-30); the repo holds the `Signer` trait and a mock. |
| SEC-6 | `SECURITY.md` says how to report a vulnerability privately (GitHub private advisory or an email set at go-public) and the supported versions. |
| SEC-7 | GitHub workflows are `workflow_dispatch` only, triggered by the owner by hand: no push, pull-request or schedule trigger, and no task adds, edits or triggers one unless the owner asks for it. `ci.yml` builds and tests (web, Rust with a throwaway Postgres and Redis, docs and spec, the two Rust backend Docker images, built and never pushed); `rust-app-template.yml` builds `templates/rust-app`. No workflow pushes an image, deploys, or reads a repository secret; third-party actions are pinned to a commit SHA. The local gates (pnpm, cargo, gitleaks, lefthook) still run before every merge. |
| SEC-8 | GitHub secret scanning and push protection are enabled at the go-public step (unavailable while the repo is private). |
| SEC-9 | Money-moving member actions (withdrawal, API key creation, security settings such as the withdrawal whitelist) need a step-up within the last 5 minutes **on the calling session**: an emailed code while `AUTH_EMAIL_CODE_ENABLED` is on, else a password re-entry, `verifyStepUpPassword { password }` (`POST /v1/auth/step-up/password`, ACC-202), which marks the session the same way (the code operations then answer `AUTH_METHOD_DISABLED`, ACC-197). `requestStepUpOtp(locale?)` (`POST /v1/auth/step-up/otp`, member bearer) mails a step-up code to the signed-in member's own email under the OTP rules of ACC-4..ACC-8 (10 minutes, 5 attempts, 60 s cooldown kept apart from sign-in's, one open challenge) and 10 per member and day; no email → `EMAIL_REQUIRED`. `verifyStepUpOtp { challengeId, code }` (`POST /v1/auth/step-up/verify`) burns it and marks the calling session stepped up until the returned `stepUpExpiresAt` (5 minutes, kept in the cache under the session); the member's other sessions do not pass on it, so a hijacked session cannot ride on the real member's code. A step-up code never signs in or confirms a contact change, and a code mailed to another member answers `OTP_EXPIRED`. `createApiKey`, `requestEmailChange`, `unlinkIdentity` and the withdrawal operations (WAL rules) answer 403 `STEP_UP_REQUIRED` without a fresh mark of the calling session; Every module checks the mark through the one guard (`Guards::require_step_up`, bound by the auth module); no module reads it another way. The web asks for the code (or, with codes off, the password) in a dialog and retries the call. |
| SEC-10 | `cargo-deny` (advisories, licences, bans, sources) and `pnpm audit --prod` gate dependency changes; a new advisory is fixed or explicitly ignored with a reason and an expiry. Policy: `apps/rust-api/deny.toml`, run by `pnpm gates:rust` (`pnpm --filter rust-api check:deny`); each `ignore` reason names its expiry date. |

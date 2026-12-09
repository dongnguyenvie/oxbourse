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
| SEC-7 | No task adds, edits or triggers a GitHub workflow (no `gh workflow run`); gates run locally (pnpm, cargo, gitleaks, lefthook). The existing workflows stay `workflow_dispatch` only, triggered by the owner by hand. CI is a later item the owner starts. |
| SEC-8 | GitHub secret scanning and push protection are enabled at the go-public step (unavailable while the repo is private). |
| SEC-9 | Money-moving member actions (withdrawal, API key creation, security settings such as the withdrawal whitelist) need an email OTP step-up within the last 5 minutes. `requestStepUpOtp` mails a code to the signed-in member's own email with the limits of a sign-in code (ACC-1..11; no email → `EMAIL_REQUIRED`); `verifyStepUpOtp { challengeId, code }` burns it, refuses a challenge for another email (`OTP_INVALID`) and marks the member stepped up until the returned `stepUpExpiresAt` (5 minutes, kept in the cache). An action without a fresh mark → 403 `STEP_UP_REQUIRED`. |
| SEC-10 | `cargo-deny` (advisories, licences, bans, sources) and `pnpm audit --prod` gate dependency changes; a new advisory is fixed or explicitly ignored with a reason and an expiry. Policy: `apps/rust-api/deny.toml`, run by `pnpm gates:rust` (`pnpm --filter rust-api check:deny`); each `ignore` reason names its expiry date. |

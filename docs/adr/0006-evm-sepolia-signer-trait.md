# 0006 Chain is EVM Sepolia only, signer behind a trait

- Status: accepted
- Date: 2026-12-09
- Spec: EXC-94

## Context

Oxbourse is for education and self-hosting, not a custodial service. Real funds would bring custody,
licensing and key-management obligations the project does not take on, and a public repository must
never hold keys (SEC-1..10).

## Decision

On-chain money is EVM Sepolia testnet only. Signing sits behind a `Signer` trait in the wallet
service; the repo ships only a test signer, and real keys, if an operator ever adds a signer, live
outside the repo. The wallet and security specs (WAL, SEC) hold the rules.

## Consequences

- No mainnet code path, so no custody of real value.
- Tests and the demo use the public test mnemonic allowed in the gitleaks config, nothing else.
- Another signer (HSM, KMS, remote) is an implementation of the trait, not a rewrite.
- Other chains are a later decision and a new ADR.

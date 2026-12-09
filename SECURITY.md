# Security policy

Oxbourse is a self-hosted exchange for education and testnets; please still report vulnerabilities
privately.

## Reporting

- Use GitHub's private vulnerability reporting ("Report a vulnerability" under the Security tab)
  once the repository is public. A contact address is added here at the go-public step (OSS-11).
- Do not open a public issue for a vulnerability. Include steps to reproduce, the affected version
  or commit, and the impact.
- We aim to acknowledge within 5 working days and to agree a disclosure date with you.

## Supported versions

Only the latest `master` and the latest release tag receive fixes while the project is `0.x`.

## Secrets

The repository never holds credentials (spec rules SEC-1..10): only `.env.example` files with fake
values, the public Anvil/Hardhat test mnemonic for tests, and a mock signer. If you find a real
secret in the repository or its history, report it as a vulnerability.

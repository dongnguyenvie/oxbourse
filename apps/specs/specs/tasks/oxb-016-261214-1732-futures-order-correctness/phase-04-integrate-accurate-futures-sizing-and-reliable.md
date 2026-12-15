---
title: OXB-16.4 Integrate accurate futures sizing and reliable close feedback
id: OXB-16.4
kind: phase
plan: OXB-16
status: done
area: web
model: opus
brainstorm: no
priority: P1
owner: continuetostop
branch: futures/order-correctness-and-close-outcomes
blocked_by: [OXB-16.2, OXB-16.3]
specs: [XUI-7, XUI-14, XUI-16, XUI-22, XUI-23, XAP-2, XAP-5]
created: 2026-12-14
updated: "2026-12-16"
order: 4
started: "2026-12-16"
finished: "2026-12-16"
minutes: 0
---

# OXB-16.4 Integrate accurate futures sizing and reliable close feedback

Plan: [OXB-16](./plan)

## Goal

The futures screen sizes/orders from the backend quote and communicates actual close outcomes,
while preserving retry identity, mobile behavior and EN/VI copy.

## Spec

XUI-7, XUI-14, XUI-16, XUI-22, XUI-23, XAP-2, XAP-5 and the preview/close rules of OXB-16.1.

## Files owned

- Create: preview composable from `pnpm gen web:composable futures-trade use-order-preview
  --operation previewFuturesOrder --export`.
- Modify: `apps/web/app/features/futures-trade/**` (handwritten source only).
- Modify: `apps/web/app/features/futures-positions/**` (handwritten source only).
- Modify: `apps/web/app/views/app/trade/futures/[symbol]/view.vue`
- Modify: `apps/web/i18n/locales/en.json`
- Modify: `apps/web/i18n/locales/vi.json`
- Modify: this phase file; do not edit generated services/models, shared fetch/realtime or package manifests.
- One owner for both locale files and the related form/close components avoids parallel copy conflicts.

## Steps

1. Merge the completed Rust phases, run `pnpm generate` and generate the preview composable.
   Import only the generated `futures` service/model modules; views and .vue files call no API.
2. Keep client syntax/tick/step checks, but replace incomplete collateral validation and sizing with
   the authenticated preview. Debounce edits, key requests by the complete draft/symbol/mode, and
   discard older responses. Re-preview after position/balance/mode/leverage changes and reconnect.
3. Keep explicit quantity and percentage intent separate. Selecting a close percentage uses the
   reducible side, not wallet leverage. Never let a stale percentage response replace a newer typed
   quantity or apply to another symbol/side. Avoid price-frame-driven request floods/feedback loops.
4. Show initial margin, fee reserves, attached reserves and total separately, including fee-only
   closes. Expose pending preview, unavailable/failed preview, no affordable size and stale quote.
   Disable submission while its required preview is missing/invalid; never use the old money check
   as a fallback. Explain that quotes are estimates and market closes can fill only partially.
5. Preserve the existing leverage-then-placement flow and one key per body for each mutation.
   If leverage succeeds and placement fails/has an unknown outcome, refresh and display the actual
   account state; do not imply leverage rolled back. An ambiguous order retry keeps the same key.
6. Unwrap the close response and map every status: REJECTED shows rejectReason; PENDING/NEW means
   waiting; PARTIALLY_FILLED says partial; FILLED means the requested order filled; unfilled
   EXPIRED/CANCELED does not report a successful close. A fill of a stale requested quantity does
   not prove the entire current position is flat: refresh positions and balances before claiming it.
7. Refresh positions/orders/wallet after actions. Track unresolved close attempts so repeated clicks,
   closing/reopening the dialog or an ambiguous network response do not silently create another
   close. A deliberately retried resolved terminal attempt gets a fresh key and current quantity.
8. Put every new message in EN and VI with explicit pending/partial/rejected/no-size/fee copy.
   Preserve feature barrels, desktop layout and phone bottom sheet; no number/float money math.
9. Leave behavioural regressions to phase 5. Record UI states and exported pure outcome helpers
   that the test phase can exercise directly; do not settle for source-regex-only tests.

## Acceptance

- [ ] The 100% control uses the quote's eligible whole-lot quantity and includes all hold reserves.
- [ ] A valid pure reduction is not blocked by full-size opening margin; close fees are visible.
- [ ] A rejected close never produces a success alert; partial/unknown/terminal outcomes and
  subsequent deliberate retries are distinct without duplicate ambiguous submissions.
- [ ] Older previews cannot overwrite a newer draft or apply to a different symbol/mode.
- [ ] Both leverage and placement outcomes are honest, including partial operation success.
- [ ] EN/VI and mobile/desktop expose all loading/failure/refusal states without API calls in views.

## Gates

- [ ] `pnpm gates:web`
- [ ] `pnpm task check`
- [ ] No tests, build, dev server or e2e in this implementation phase.

## Notes

The preview is an estimate at captured inputs; the gateway remains authoritative. Preserve existing
chart/index source and order-book/realtime behavior. Funding/index header additions are deferred.
Cross-feature reuse goes through barrels; any purely local component stays with its owning feature.

## Log

- 2026-12-16 todo → in-progress (continuetostop): implemented on futures/order-correctness-and-close-outcomes
- 2026-12-16 in-progress → done (continuetostop) in 0m: gates: gates:rust, gates:web, gates:spec, typecheck:all, test:rust:full pass

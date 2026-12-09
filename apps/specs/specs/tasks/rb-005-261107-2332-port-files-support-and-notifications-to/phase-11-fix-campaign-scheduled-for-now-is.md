---
title: "RB-5.11 Fix: Campaign scheduled for now is never dispatched"
id: RB-5.11
kind: phase
plan: RB-5
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: RB-5.7
specs: [ENG-342, APP-15, NTF-1, NTF-7, MKT-1, MKT-7]
created: 2026-11-08
updated: "2026-11-08"
order: 11
finished: "2026-11-08"
---

# RB-5.11 Fix: Campaign scheduled for now is never dispatched

Plan: [RB-5](./plan) · found by [RB-5.7](./phase-07-tests-b-uploads-push-delivery-webhooks)

## Bug

- Failing test: files_support_notifications_flows › campaign_schedule_dispatch_and_send_reach_consenting_members_only
- Expected: POST /v1/admin/campaigns/{id}/schedule with scheduledAt=now ends with the campaign dispatched (SENDING/SENT, one delivery per consenting member)
- Actual: scheduling a campaign for now loses its dispatch job: admin_schedule_campaign enqueues marketing.dispatch (delay 0) before the DRAFT→SCHEDULED transition; the worker runs start_dispatch first, finds the campaign still DRAFT, returns Ok and the job is lost: campaign stays SCHEDULED forever (same order in Go schedule_campaign.go). Fix: transition first then enqueue, or retry when the campaign is not yet SCHEDULED

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-5.7.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-5.7 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → done: admin_schedule_campaign now transitions DRAFT->SCHEDULED before enqueueing marketing.dispatch (reverts to DRAFT if enqueue fails), so a delay-0 job finds SCHEDULED. Gates pass. Tests needed: RB-5.7 rerun of campaign_schedule_dispatch_and_send. Go schedule_campaign.go has the same order (not changed).

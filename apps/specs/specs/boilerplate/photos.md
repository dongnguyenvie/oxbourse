---
title: Photos
description: Member photo gallery — upload through files, list, delete, reorder, and reading another member's gallery.
order: 19
prefixes: [PHO]
covers: 'Member gallery upload (presign, PUT, confirm), image normalisation, limits, list, delete, reorder, other members'' galleries, signed URLs'
---

# Photos

Each member has one ordered photo gallery; a demo module of the boilerplate. Phase: 🟢 MVP.
Block rules are in [Safety](/specs/boilerplate/safety); storage is the `files` component.

## Gallery

| ID | Rule |
|---|---|
| PHO-1 | A gallery holds 0 to 9 photos (`PHOTO_LIMITS.max` in `packages/core`). There is no minimum. Creating an upload when the gallery is full → `PHOTOS_MAX`. |
| PHO-2 | Accepted input: JPEG, PNG, WebP, HEIC (`PHOTO_LIMITS.contentTypes`); ≤ 10 MB (`PHOTO_LIMITS.maxBytes`); shortest side ≥ 320 px (`PHOTO_LIMITS.minSidePx`) → else `PHOTO_INVALID`. |
| PHO-3 | Upload flow, through `files`: `createPhotoUpload { contentType, sizeBytes }` checks PHO-1 / PHO-2 and returns `{ uploadId, url, headers, expiresAt }`, a presigned PUT to a private object. The client PUTs the bytes with the same `Content-Type` and length, then calls `confirmPhotoUpload { uploadId, width, height, position? }`: the server checks the object exists with the declared size and type and creates the photo. Confirm is idempotent. Unconfirmed uploads are discarded after 24 h. |
| PHO-4 | On confirm the original is normalised by the `imageproc` component: HEIC is converted to JPEG and all metadata (EXIF, including GPS) is stripped, written back under the same key. The client may compress first (JPEG, longest side ≤ 1600 px); the server never trusts it to strip metadata. A photo is visible as soon as it is confirmed: there is no screening step. |
| PHO-5 | Photos have `position` 0–8, contiguous; position 0 is shown first. `confirmPhotoUpload` inserts at the optional `position` and shifts later photos down; omitted or beyond the end means last, so parallel uploads confirmed out of order keep the order the member picked. |
| PHO-6 | `myPhotos` lists the member's own photos in position order. |
| PHO-7 | `deletePhoto` removes one of the member's own photos (another member's id → `NOT_FOUND`). Deletion is soft (the row keeps `deleted_at`), positions are compacted, and the storage object is removed by the background file cleanup. |
| PHO-8 | `reorderPhotos { ids }` takes the complete ordered list of the member's photo ids; a missing, repeated or foreign id → `INVALID_ORDER`, and nothing changes. |
| PHO-9 | `memberPhotos` returns another member's gallery in position order. It answers `NOT_FOUND` when the member does not exist, is not visible (suspended, banned, deleted, [Accounts](/specs/boilerplate/accounts#member-status)) or either member blocked the other (P2.1, P3.4); the block check goes through a `BlockChecker` consumer trait the photos `app` layer declares and `safety_port` satisfies (ENG-583, SAF-40). |
| PHO-10 | A photo's `url` is a short-lived signed GET URL (the storage presign TTL, 15 min by default), or a CDN URL when `PHOTO_CDN_URL` is set. Clients refetch rather than cache URLs. |
| PHO-11 | The account purge (ACC-61) deletes the member's photos and their objects; copies held as report evidence (SAF-34) are kept. |
| PHO-12 | `modules/photos_port` answers the first photo (position 0) of many members in one call, as signed URLs (PHO-10) keyed by member id, absent for an empty gallery; the member directory (ACC-192) and the conversation list (CHA-22) read it through a consumer trait they declare in their own `app` layer (ENG-583). |

## API

Module `photos`. Table: `photos` (member id listed in `crates/modules/users/src/domain/registry.rs`, ENG-129).

| Operation | Route | Notes |
|---|---|---|
| `createPhotoUpload` | `POST /v1/photos/uploads` | PHO-1..3. |
| `confirmPhotoUpload` | `POST /v1/photos` | PHO-3..5. Returns `{ photo }`. |
| `myPhotos` | `GET /v1/photos` | PHO-6. Returns `{ data }` (at most 9, no paging). |
| `deletePhoto` | `DELETE /v1/photos/{id}` | PHO-7. |
| `reorderPhotos` | `PUT /v1/photos/order` | PHO-8. Returns `{ data }` in the new order. |
| `memberPhotos` | `GET /v1/members/{memberId}/photos` | PHO-9. Returns `{ data }`. |

A photo is `{ id, url, position, width, height, createdAt }`.

## Error codes

- `PHOTOS_MAX`: the gallery already holds `PHOTO_LIMITS.max` photos (PHO-1).
- `PHOTO_INVALID`: type, size or dimensions outside PHO-2, or the confirmed object does not match the upload (PHO-3).
- `INVALID_ORDER`: the reorder list is not exactly the member's photo ids (PHO-8).
- `NOT_FOUND`: unknown or foreign photo, unknown upload, or a gallery hidden by PHO-9.

## Acceptance

1. Uploading a HEIC photo with GPS EXIF stores a JPEG with no metadata, shown in `myPhotos` at once.
2. A 10th upload returns `PHOTOS_MAX`; deleting the last remaining photo succeeds.
3. `reorderPhotos` with one id missing returns `INVALID_ORDER` and keeps the old order.
4. After A blocks B, `memberPhotos` for A requested by B (and for B by A) returns `NOT_FOUND`.

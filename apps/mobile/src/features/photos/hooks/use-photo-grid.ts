import { randomUUID } from 'expo-crypto';
import { useCallback, useRef, useState } from 'react';
import { PHOTO_LIMITS } from '@repo/core';
import { attempt, fail, internalError, ok, type ApiError, type Photo, type Result } from '@/core/api';
import { IMAGE_CONTENT_TYPE, type LocalImage } from '@/shared/utils/image';
import { reportError } from '@/core/observability';
import { putMedia } from '@/core/upload';
import {
  confirmPhotoUpload,
  createPhotoUpload,
  deletePhoto,
  reorderPhotos,
  useMyPhotos,
} from '@/core/api/__generated__/photos/photos';
import { preparePhoto } from '../prepare';

/** A local photo on its way to the API; it becomes a server photo once confirmed. */
export type PhotoUpload = {
  key: string;
  original: LocalImage;
  status: 'uploading' | 'failed';
  /** 0–1 of the PUT. */
  progress: number;
  /** API or local error (`photos.errors.<code>`) while `failed`. */
  error: ApiError | null;
  /** Set once the bytes are stored, so a retry only repeats `confirmPhotoUpload`. */
  uploaded: { uploadId: string; width: number; height: number } | null;
};

/**
 * The member's photos plus uploads in flight, for the gallery tab.
 * Upload: resize → `createPhotoUpload` → PUT with progress → `confirmPhotoUpload` (PHO-3).
 * PUTs run in parallel; confirms run one at a time in queue order, because the API appends each
 * confirmed photo at the next position: picking two at once keeps the first picked one first.
 */
export function usePhotoGrid() {
  const query = useMyPhotos();
  const [uploads, setUploads] = useState<PhotoUpload[]>([]);
  const [removing, setRemoving] = useState<string | null>(null);
  /** Settles when the last queued upload is done confirming (or failed). */
  const confirmTurn = useRef<Promise<void>>(Promise.resolve());

  const photos: Photo[] = [...(query.data?.data ?? [])].sort((a, b) => a.position - b.position);
  const freeSlots = Math.max(0, PHOTO_LIMITS.max - photos.length - uploads.length);

  const patch = useCallback((key: string, next: Partial<PhotoUpload>) => {
    setUploads((list) => list.map((u) => (u.key === key ? { ...u, ...next } : u)));
  }, []);

  const { refetch } = query;
  const reload = useCallback(() => refetch(), [refetch]);

  const run = useCallback(
    async (upload: PhotoUpload) => {
      const { key } = upload;
      patch(key, { status: 'uploading', progress: upload.uploaded ? 1 : 0, error: null });
      // Reserve the confirm turn now, before any await, so it follows the queue order.
      const previous = confirmTurn.current;
      let release = () => {};
      confirmTurn.current = new Promise((resolve) => (release = resolve));
      const send = async (): Promise<Result> => {
        let uploaded = upload.uploaded;
        if (!uploaded) {
          const image = await preparePhoto(upload.original);
          if (Math.min(image.width, image.height) < PHOTO_LIMITS.minSidePx)
            return fail({ code: 'PHOTO_INVALID' });
          const put = await putMedia({
            file: { uri: image.uri, contentType: IMAGE_CONTENT_TYPE },
            create: async (sizeBytes) => {
              const created = await attempt(() =>
                createPhotoUpload({ contentType: IMAGE_CONTENT_TYPE, sizeBytes }),
              );
              return created.ok
                ? ok({ uploadId: created.value.uploadId, uploadUrl: created.value.url })
                : created;
            },
            onProgress: (progress) => patch(key, { progress }),
          });
          if (!put.ok) return put;
          uploaded = { uploadId: put.value.uploadId, width: image.width, height: image.height };
          patch(key, { uploaded, progress: 1 });
        }
        await previous;
        const confirmed = await attempt(() => confirmPhotoUpload(uploaded));
        return confirmed.ok ? ok() : confirmed;
      };
      try {
        const result = await send();
        if (!result.ok) return patch(key, { status: 'failed', error: result.error });
        await reload();
        setUploads((list) => list.filter((u) => u.key !== key));
      } catch (error) {
        reportError(error, 'photos.upload');
        patch(key, { status: 'failed', error: internalError() });
      } finally {
        // A failure before the turn still waits for it, so a later upload never jumps ahead.
        void previous.then(release);
      }
    },
    [patch, reload],
  );

  /** Queues picked images, up to the free slots; extra ones are dropped. */
  const add = useCallback(
    (images: LocalImage[]) => {
      const queued: PhotoUpload[] = images.slice(0, freeSlots).map((original) => ({
        key: randomUUID(),
        original,
        status: 'uploading',
        progress: 0,
        error: null,
        uploaded: null,
      }));
      if (queued.length === 0) return;
      setUploads((list) => [...list, ...queued]);
      queued.forEach((u) => void run(u));
    },
    [freeSlots, run],
  );

  const retry = useCallback((upload: PhotoUpload) => void run(upload), [run]);

  const discard = useCallback((key: string) => setUploads((list) => list.filter((u) => u.key !== key)), []);

  /** Deletes a server photo; a gallery has no minimum (PHO-1, PHO-7). */
  const remove = useCallback(
    async (photoId: string): Promise<Result> => {
      setRemoving(photoId);
      const result = await attempt(() => deletePhoto(photoId));
      await reload();
      setRemoving(null);
      return result.ok ? ok() : result;
    },
    [reload],
  );

  /** PHO-8: the complete ordered list of the member's photo ids; position 0 is shown first. */
  const reorder = useCallback(
    async (photoIds: string[]): Promise<Result> => {
      const result = await attempt(() => reorderPhotos({ ids: photoIds }));
      await reload();
      return result.ok ? ok() : result;
    },
    [reload],
  );

  return {
    photos,
    uploads,
    loading: query.isPending,
    freeSlots,
    uploading: uploads.some((u) => u.status === 'uploading'),
    removing,
    add,
    retry,
    discard,
    remove,
    reorder,
  };
}

export type PhotoGridState = ReturnType<typeof usePhotoGrid>;

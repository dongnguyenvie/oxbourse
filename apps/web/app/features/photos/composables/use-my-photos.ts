import { ErrorCode, PHOTO_LIMITS } from '@repo/core';
import {
  confirmPhotoUpload,
  createPhotoUpload,
  deletePhoto as deletePhotoRequest,
  myPhotos,
  reorderPhotos,
} from '~/core/api/__generated__/member/photos/photos';
import type { Photo } from '~/core/api/__generated__/member/models';
import { reportError } from '~/core/analytics/report-error';
import { apiFailure, errorFailure, WebErrorCode, type ApiFailure } from '~/core/api/api-errors';
import { PHOTO_UPLOAD_TYPE } from '../photo-limits';
import { putWithProgress } from '../put-with-progress';
import { PhotoFileError, resizeImage } from '../resize-image';
import { computed, onScopeDispose, ref } from 'vue';

/** A file on its way up: shown as a tile with a progress ring until it becomes a photo. */
export interface PendingUpload {
  key: string;
  previewUrl: string;
  /** 0..1 */
  progress: number;
  /** Set when this upload failed; the tile then offers a dismiss. */
  failure: ApiFailure | null;
}

/**
 * The member's own photos with the web upload flow:
 * resize → `createPhotoUpload` → presigned PUT with progress →
 * `confirmPhotoUpload`. Files go up one at a time so they take positions in
 * the order they were picked. Used by the gallery page.
 */
export function useMyPhotos() {
  const photos = ref<Photo[]>([]);
  const uploads = ref<PendingUpload[]>([]);
  const failure = ref<ApiFailure | null>(null);

  const loading = ref(false);

  const activeUploads = computed(() => uploads.value.filter((upload) => !upload.failure).length);
  /** Uploads in flight keep their slot. */
  const freeSlots = computed(() => Math.max(0, PHOTO_LIMITS.max - photos.value.length - activeUploads.value));
  const busy = computed(() => activeUploads.value > 0);

  async function refresh(): Promise<ApiFailure | null> {
    loading.value = true;
    try {
      const data = await myPhotos();
      photos.value = [...(data.data ?? [])].sort((a, b) => a.position - b.position);
      return null;
    } catch (error) {
      failure.value = errorFailure(error);
      return failure.value;
    } finally {
      loading.value = false;
    }
  }

  function patchUpload(key: string, patch: Partial<PendingUpload>) {
    uploads.value = uploads.value.map((upload) => (upload.key === key ? { ...upload, ...patch } : upload));
  }

  function dismissUpload(key: string) {
    const upload = uploads.value.find((item) => item.key === key);
    if (upload) URL.revokeObjectURL(upload.previewUrl);
    uploads.value = uploads.value.filter((item) => item.key !== key);
  }

  /** One file through resize, create, PUT and confirm; the failure of the step that failed, else `null`. */
  async function uploadOne(file: File, key: string): Promise<ApiFailure | null> {
    if (
      !(PHOTO_LIMITS.contentTypes as readonly string[]).includes(file.type) &&
      !file.type.startsWith('image/')
    ) {
      return apiFailure(WebErrorCode.PHOTO_UNREADABLE);
    }
    let image: Awaited<ReturnType<typeof resizeImage>>;
    try {
      image = await resizeImage(file);
    } catch (error) {
      if (error instanceof PhotoFileError) return apiFailure(error.code);
      reportError(error, 'photos.resize');
      return apiFailure(WebErrorCode.UPLOAD_FAILED);
    }
    if (image.blob.size > PHOTO_LIMITS.maxBytes) return apiFailure(WebErrorCode.PHOTO_TOO_LARGE);

    let uploadId: string;
    let uploadUrl: string;
    let uploadHeaders: Record<string, string> | undefined;
    try {
      ({
        uploadId,
        url: uploadUrl,
        headers: uploadHeaders,
      } = await createPhotoUpload({
        contentType: PHOTO_UPLOAD_TYPE,
        sizeBytes: image.blob.size,
      }));
    } catch (error) {
      return errorFailure(error);
    }

    try {
      await putWithProgress(
        uploadUrl,
        image.blob,
        PHOTO_UPLOAD_TYPE,
        // The PUT is most of the wait; leave the last slice for confirm.
        (fraction) => patchUpload(key, { progress: fraction * 0.95 }),
        undefined,
        uploadHeaders,
      );
    } catch {
      // A dropped connection or a refused PUT: the tile says so and the member retries.
      return apiFailure(WebErrorCode.UPLOAD_FAILED);
    }

    try {
      const confirmed = await confirmPhotoUpload({ uploadId, width: image.width, height: image.height });
      photos.value = [...photos.value, confirmed.photo].sort((a, b) => a.position - b.position);
    } catch (error) {
      return errorFailure(error);
    }
    dismissUpload(key);
    return null;
  }

  let queue: Promise<void> = Promise.resolve();

  /** Takes up to the free slots from `files`; extra files are reported as `PHOTOS_MAX`. */
  function addFiles(files: Iterable<File>) {
    failure.value = null;
    const picked = [...files].filter(
      (file) => file.type.startsWith('image/') || file.name.toLowerCase().endsWith('.heic'),
    );
    const accepted = picked.slice(0, freeSlots.value);
    if (accepted.length < picked.length) failure.value = apiFailure(ErrorCode.PHOTOS_MAX);
    for (const file of accepted) {
      const key = crypto.randomUUID();
      uploads.value = [
        ...uploads.value,
        { key, previewUrl: URL.createObjectURL(file), progress: 0, failure: null },
      ];
      queue = queue.then(async () => {
        const uploadFailure = await uploadOne(file, key);
        if (uploadFailure) patchUpload(key, { failure: uploadFailure });
      });
    }
  }

  async function deletePhoto(id: string): Promise<ApiFailure | null> {
    failure.value = null;
    try {
      await deletePhotoRequest(id);
    } catch (error) {
      failure.value = errorFailure(error);
      return failure.value;
    }
    // Positions are compacted server-side; reload rather than guess.
    return refresh();
  }

  /** Moves a photo and sends the full new order. */
  async function movePhoto(from: number, to: number): Promise<ApiFailure | null> {
    if (from === to || from < 0 || to < 0 || from >= photos.value.length || to >= photos.value.length)
      return null;
    failure.value = null;
    const previous = photos.value;
    const next = [...previous];
    const [moved] = next.splice(from, 1);
    next.splice(to, 0, moved!);
    photos.value = next;
    try {
      const data = await reorderPhotos({ ids: next.map((photo) => photo.id) });
      photos.value = [...(data.data ?? [])].sort((a, b) => a.position - b.position);
      return null;
    } catch (error) {
      photos.value = previous;
      failure.value = errorFailure(error);
      return failure.value;
    }
  }

  onScopeDispose(() => {
    for (const upload of uploads.value) URL.revokeObjectURL(upload.previewUrl);
  });

  return {
    photos,
    uploads,
    failure,
    freeSlots,
    busy,
    loading,
    refresh,
    addFiles,
    dismissUpload,
    deletePhoto,
    movePhoto,
  };
}

import { PHOTO_LIMITS } from '@repo/core';
import { WebErrorCode } from '~/core/api/api-errors';
import { PHOTO_JPEG_QUALITY, PHOTO_MAX_SIDE_PX, PHOTO_UPLOAD_TYPE } from './photo-limits';

export interface ResizedImage {
  blob: Blob;
  width: number;
  height: number;
}

/** A file the browser cannot decode (e.g. HEIC outside Safari) or one too small. */
export class PhotoFileError extends Error {
  constructor(
    readonly code:
      | typeof WebErrorCode.PHOTO_UNREADABLE
      | typeof WebErrorCode.PHOTO_TOO_SMALL
      | typeof WebErrorCode.PHOTO_TOO_LARGE,
  ) {
    super(code);
  }
}

/**
 * Re-encodes a picked file as JPEG with the longest side at most 1080 px,
 * never upscaling and never taking the shortest side below the API's 320 px
 * minimum. Drawing to a canvas applies the EXIF orientation and drops every
 * metadata block, GPS included.
 */
export async function resizeImage(file: File): Promise<ResizedImage> {
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' });
  } catch {
    // The browser cannot decode it (HEIC outside Safari, a broken file): the member picks another.
    throw new PhotoFileError(WebErrorCode.PHOTO_UNREADABLE);
  }
  try {
    const long = Math.max(bitmap.width, bitmap.height);
    const short = Math.min(bitmap.width, bitmap.height);
    if (short < PHOTO_LIMITS.minSidePx) throw new PhotoFileError(WebErrorCode.PHOTO_TOO_SMALL);
    const scale = Math.min(1, Math.max(PHOTO_MAX_SIDE_PX / long, PHOTO_LIMITS.minSidePx / short));
    const width = Math.round(bitmap.width * scale);
    const height = Math.round(bitmap.height * scale);

    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext('2d');
    if (!context) throw new PhotoFileError(WebErrorCode.PHOTO_UNREADABLE);
    // JPEG has no alpha: a transparent PNG would otherwise turn black.
    context.fillStyle = '#ffffff';
    context.fillRect(0, 0, width, height);
    context.drawImage(bitmap, 0, 0, width, height);

    const blob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob(resolve, PHOTO_UPLOAD_TYPE, PHOTO_JPEG_QUALITY),
    );
    if (!blob) throw new PhotoFileError(WebErrorCode.PHOTO_UNREADABLE);
    return { blob, width, height };
  } finally {
    bitmap.close();
  }
}

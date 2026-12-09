import { ErrorCode, MESSAGE_LIMITS } from '@repo/core';
import { WebErrorCode } from '~/core/api/api-errors';
import { CHAT_PHOTO_MAX_SIDE_PX, CHAT_PHOTO_TYPE } from './chat-types';

const JPEG_QUALITY = 0.85;

/** A file the browser cannot decode (HEIC outside Safari, not an image) or one over 10 MB (CHA-7). */
export class ChatPhotoError extends Error {
  constructor(readonly code: typeof ErrorCode.PHOTO_UNSUPPORTED | typeof WebErrorCode.PHOTO_TOO_LARGE) {
    super(code);
  }
}

/**
 * CHA-7 in the browser: re-encodes a picked, pasted or dropped image as JPEG
 * with the longest side at most 1600 px, never upscaled. Drawing to a canvas
 * applies the EXIF orientation and drops every metadata block, GPS included.
 */
export async function resizeChatPhoto(file: File): Promise<Blob> {
  if (!file.type.startsWith('image/')) throw new ChatPhotoError(ErrorCode.PHOTO_UNSUPPORTED);
  if (file.size > MESSAGE_LIMITS.photoMaxBytes) throw new ChatPhotoError(WebErrorCode.PHOTO_TOO_LARGE);
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' });
  } catch {
    // Not decodable here (HEIC outside Safari, not an image): the member's file, not a bug.
    throw new ChatPhotoError(ErrorCode.PHOTO_UNSUPPORTED);
  }
  try {
    const scale = Math.min(1, CHAT_PHOTO_MAX_SIDE_PX / Math.max(bitmap.width, bitmap.height));
    const width = Math.round(bitmap.width * scale);
    const height = Math.round(bitmap.height * scale);
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const context = canvas.getContext('2d');
    if (!context) throw new ChatPhotoError(ErrorCode.PHOTO_UNSUPPORTED);
    // JPEG has no alpha: a transparent PNG would otherwise turn black.
    context.fillStyle = '#ffffff';
    context.fillRect(0, 0, width, height);
    context.drawImage(bitmap, 0, 0, width, height);
    const blob = await new Promise<Blob | null>((resolve) =>
      canvas.toBlob(resolve, CHAT_PHOTO_TYPE, JPEG_QUALITY),
    );
    if (!blob) throw new ChatPhotoError(ErrorCode.PHOTO_UNSUPPORTED);
    return blob;
  } finally {
    bitmap.close();
  }
}

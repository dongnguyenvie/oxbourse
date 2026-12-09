import { FileStatus } from '../enums/file-media.enum';

/**
 * `ATTACHED` must never be here: an attached file backs a gallery photo or a
 * chat message, so the orphan cleanup deleting its S3 object would break it.
 */
export const DELETABLE_FILE_STATUSES: readonly FileStatus[] = [
  FileStatus.PENDING,
  FileStatus.UPLOADED,
  FileStatus.DELETED,
];

/** APP-15 / APP-20b: a support screenshot is at most 5 MB. */
export const SUPPORT_SCREENSHOT_MAX_BYTES = 5 * 1024 * 1024;

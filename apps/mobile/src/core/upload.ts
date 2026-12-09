import { fail, internalError, ok, type Result } from '@/core/api';
import { reportError } from '@/core/observability';

/** Bytes of a local file, for the presigned PUT and the declared size. */
async function readFile(uri: string): Promise<Blob> {
  const res = await fetch(uri);
  return res.blob();
}

/**
 * PUTs `body` to a presigned URL with the given `Content-Type` (PHO-3). XMLHttpRequest
 * rather than fetch because only it reports upload progress (0–1).
 */
function putWithProgress(
  url: string,
  body: Blob,
  contentType: string,
  onProgress?: (fraction: number) => void,
): Promise<void> {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open('PUT', url);
    xhr.setRequestHeader('Content-Type', contentType);
    xhr.upload.onprogress = (event) => {
      if (onProgress && event.lengthComputable && event.total > 0) onProgress(event.loaded / event.total);
    };
    xhr.onload = () =>
      xhr.status >= 200 && xhr.status < 300
        ? resolve()
        : reject(new Error(`Upload failed with HTTP ${xhr.status}`));
    xhr.onerror = () => reject(new Error('Upload failed'));
    xhr.ontimeout = () => reject(new Error('Upload timed out'));
    xhr.send(body);
  });
}

type MediaFile = {
  uri: string;
  contentType: string;
  /** Checked on the bytes read before `create`; over it fails with `tooLargeCode`. */
  maxBytes?: number;
  tooLargeCode?: string;
};

export type PutMediaOptions<U extends { uploadUrl: string }> = {
  file: MediaFile;
  /** The feature's create mutation for `sizeBytes`, as a Result carrying the presigned `uploadUrl`. */
  create: (sizeBytes: number) => Promise<Result<U>>;
  onProgress?: (fraction: number) => void;
};

/**
 * Create → PUT (ENG-342): reads the file, runs `create`, PUTs the bytes to its `uploadUrl`.
 * Resolves with what `create` returned (the upload id the next step needs). A failed PUT is
 * `NETWORK`; anything unexpected is reported and `INTERNAL`. For a flow whose last step is not a
 * plain confirm (a chat message carrying the id, photos confirming in queue order).
 */
export async function putMedia<U extends { uploadUrl: string }>({
  file,
  create,
  onProgress,
}: PutMediaOptions<U>): Promise<Result<U>> {
  let body: Blob;
  try {
    body = await readFile(file.uri);
  } catch (error) {
    reportError(error, 'upload.read');
    return fail(internalError());
  }
  if (file.maxBytes !== undefined && body.size > file.maxBytes)
    return fail({ code: file.tooLargeCode ?? 'FILE_TOO_LARGE' });
  const created = await create(body.size);
  if (!created.ok) return created;
  try {
    await putWithProgress(created.value.uploadUrl, body, file.contentType, onProgress);
  } catch {
    // The signed URL refused or the connection dropped: the member retries.
    return fail({ code: 'NETWORK' });
  }
  return ok(created.value);
}

/** Create → PUT → confirm, the whole upload of one media file as one Result. */
export async function uploadMedia<U extends { uploadUrl: string }, T>({
  confirm,
  ...options
}: PutMediaOptions<U> & { confirm: (upload: U) => Promise<Result<T>> }): Promise<Result<T>> {
  const put = await putMedia(options);
  return put.ok ? confirm(put.value) : put;
}

import {
  confirmSupportScreenshotUpload,
  createSupportScreenshotUpload,
  submitSupportRequest as submitSupportRequestRequest,
} from '~/core/api/__generated__/member/support/support';
import type {
  CreateSupportScreenshotUploadInputBody,
  SubmitSupportRequestInputBody,
} from '~/core/api/__generated__/member/models';
import {
  apiFailure,
  errorFailure,
  WebErrorCode,
  type ActionResult,
  type ApiFailure,
} from '~/core/api/api-errors';
import { putWithProgress } from './put-with-progress';

/** APP-20b: presign, PUT and confirm the screenshot; the id goes on the request. A failed PUT reads as `NETWORK`. */
export async function uploadSupportScreenshot(file: File): Promise<ActionResult<string>> {
  let created;
  try {
    created = await createSupportScreenshotUpload({
      filename: file.name || 'screenshot',
      contentType: file.type as CreateSupportScreenshotUploadInputBody['contentType'],
      fileSize: file.size,
    });
  } catch (error) {
    return { data: null, failure: errorFailure(error) };
  }
  const { uploadUrl, file: stored } = created.upload;
  try {
    await putWithProgress(uploadUrl, file, file.type, () => undefined);
  } catch {
    // The storage PUT has no API code: it failed in transit.
    return { data: null, failure: apiFailure(WebErrorCode.NETWORK) };
  }
  try {
    await confirmSupportScreenshotUpload(stored.id);
  } catch (error) {
    return { data: null, failure: errorFailure(error) };
  }
  return { data: stored.id, failure: null };
}

/** APP-15..17: `submitSupportRequest`. A signed-in request is linked by the bearer token; signed out, the API needs the email. */
export async function submitSupportRequest(input: SubmitSupportRequestInputBody): Promise<ApiFailure | null> {
  try {
    await submitSupportRequestRequest(input);
    return null;
  } catch (error) {
    return errorFailure(error);
  }
}

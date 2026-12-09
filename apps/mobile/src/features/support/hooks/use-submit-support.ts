import { SUPPORT_SCREENSHOT_MAX_BYTES, type SupportCategory } from '@repo/core';
import { attempt, ok, usePending, type Result } from '@/core/api';
import {
  confirmSupportScreenshotUpload,
  createSupportScreenshotUpload,
  submitSupportRequest,
} from '@/core/api/__generated__/support/support';
import { getClientInfo } from '@/core/session';
import { IMAGE_CONTENT_TYPE } from '@/shared/utils/image';
import { uploadMedia } from '@/core/upload';

/** APP-17: sends the ticket with app version, platform and locale; the API adds the member when signed in. */
export function useSubmitSupport() {
  const { pending, track } = usePending();

  /** APP-20b: presign, PUT and confirm a `SUPPORT_SCREENSHOT`; resolves with the file id. */
  function uploadScreenshot(uri: string): Promise<Result<string>> {
    return uploadMedia({
      file: {
        uri,
        contentType: IMAGE_CONTENT_TYPE,
        maxBytes: SUPPORT_SCREENSHOT_MAX_BYTES,
        tooLargeCode: 'SCREENSHOT_TOO_LARGE',
      },
      create: async (fileSize) => {
        const result = await attempt(() =>
          createSupportScreenshotUpload({
            filename: 'screenshot.jpg',
            contentType: IMAGE_CONTENT_TYPE,
            fileSize,
          }),
        );
        return result.ok ? ok(result.value.upload) : result;
      },
      confirm: async ({ file }) => {
        const result = await attempt(() => confirmSupportScreenshotUpload(file.id));
        return result.ok ? ok(file.id) : result;
      },
    });
  }

  const submit = (input: {
    category: SupportCategory;
    message: string;
    email: string | null;
    locale: string;
    screenshotUri?: string | null;
  }): Promise<Result> =>
    track(async () => {
      const { appVersion, platform } = getClientInfo();
      let attachmentFileId: string | null = null;
      if (input.screenshotUri) {
        const uploaded = await uploadScreenshot(input.screenshotUri);
        if (!uploaded.ok) return uploaded;
        attachmentFileId = uploaded.value;
      }
      const result = await attempt(() =>
        submitSupportRequest({
          category: input.category,
          message: input.message,
          email: input.email ?? undefined,
          locale: input.locale === 'vi' ? 'vi' : 'en',
          appVersion,
          platform,
          attachmentFileId: attachmentFileId ?? undefined,
        }),
      );
      return result.ok ? ok() : result;
    });
  return { submit, pending };
}

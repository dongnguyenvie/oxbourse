import type { OtpChallenge } from '~/core/api/__generated__/member/models';

/**
 * An emailed code waiting to be typed (ACC-1, ACC-122): the API's challenge
 * (`resendAvailableAt` is when "Send a new code" is allowed, ACC-7) plus the address.
 */
export type EmailChallenge = OtpChallenge & { email: string };

export type CodeChallenge = EmailChallenge;

/** What an `ACCOUNT_PENDING_DELETION` sign-in left for the restore page (ACC-103). */
export interface PendingRestore {
  /** `null` once the purge date passed: only the unavailable message is shown. */
  restoreToken: string | null;
  purgeAt: string | null;
  redirect: string | null;
}

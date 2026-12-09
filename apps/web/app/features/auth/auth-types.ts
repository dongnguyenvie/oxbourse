import type { ErrorCode } from '@repo/core';
import type { OtpChallenge } from '~/core/api/__generated__/member/models';

/**
 * An emailed code waiting to be typed (ACC-1, ACC-122): the API's challenge
 * (`resendAvailableAt` is when "Send a new code" is allowed, ACC-7) plus the address.
 */
export type EmailChallenge = OtpChallenge & { email: string };

/**
 * An SMS code waiting to be typed (ACC-150). `phone` is E.164 as sent, or the
 * national number plus `country`; shown back to the member. `e164` is the number
 * the API normalised it to (ACC-152).
 */
export type PhoneChallenge = OtpChallenge & {
  phone: string;
  country: string;
  e164: string;
};

export type CodeChallenge = EmailChallenge | PhoneChallenge;

/** What an `ACCOUNT_BANNED` / `ACCOUNT_SUSPENDED` sign-in left for the appeal page (MOD-81, MOD-89). */
export interface PendingAppeal {
  code: typeof ErrorCode.ACCOUNT_BANNED | typeof ErrorCode.ACCOUNT_SUSPENDED;
  until: string | null;
  reasonCategory: string | null;
  /** NONE, PENDING, UPHELD, OVERTURNED or UNAVAILABLE. */
  appealStatus: string;
  /** Single-use, 30 min; only with `NONE`. */
  appealToken: string | null;
}

/** What an `ACCOUNT_PENDING_DELETION` sign-in left for the restore page (ACC-103). */
export interface PendingRestore {
  /** `null` once the purge date passed: only the unavailable message is shown. */
  restoreToken: string | null;
  purgeAt: string | null;
  redirect: string | null;
}

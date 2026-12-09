import type { AppealStatus } from '@repo/core';
import type { ApiError, Result } from '@/core/api';

/** An auth refusal: an `ApiError` with the extras only sign-in, restore and appeal use (ENG-95). */
export interface AuthError extends ApiError {
  /** With `ACCOUNT_PENDING_DELETION`: single-use, 15 min; null once the purge date passed (ACC-103). */
  restoreToken?: string | null;
  /** With `ACCOUNT_BANNED` / `ACCOUNT_SUSPENDED` (MOD-81). */
  appealStatus?: AppealStatus;
  reasonCategory?: string | null;
  /** Single-use, 30 min; only while `appealStatus` is `NONE`. */
  appealToken?: string | null;
}

export type AuthResult<T = void> = Result<T, AuthError>;

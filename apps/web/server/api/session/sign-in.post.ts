import { defineEventHandler, readBody } from 'h3';
import { WebErrorCode } from '~/core/api/api-errors';
import { callRest, issueSession, routeError, type ApiAuthPayload } from '~/core/session/server/session-api';
import { SIGN_IN_METHODS, type SignInMethod, type SignInRequest } from '~/core/session/session-types';
import { useRuntimeConfig } from '#imports';

/** Sign-in methods and the REST operation each one maps to (ACC-10, ACC-13, ACC-103, ACC-150). */
const SIGN_IN_PATHS: Record<SignInMethod, string> = {
  emailOtp: '/v1/auth/email-otp/verify',
  phoneOtp: '/v1/auth/phone-otp/verify',
  google: '/v1/auth/google',
  apple: '/v1/auth/apple',
  facebook: '/v1/auth/facebook',
  /** ACC-103: the `restoreToken` from an `ACCOUNT_PENDING_DELETION` sign-in. */
  restore: '/v1/account-restores',
};

/**
 * POST /api/session/sign-in — finishes a member sign-in (verified email / phone OTP, Google, Apple
 * or Facebook token) through the matching API operation, keeps the refresh token in the cookie and
 * returns the access token.
 */
export default defineEventHandler(async (event) => {
  const body = await readBody<SignInRequest | undefined>(event);
  if (
    !body ||
    !SIGN_IN_METHODS.includes(body.method) ||
    typeof body.input !== 'object' ||
    body.input === null
  ) {
    throw routeError(400, WebErrorCode.INVALID_REQUEST);
  }

  // The body's `input` is untrusted JSON; the API validates it against the operation's input type.
  const result = await callRest<{ session: ApiAuthPayload }>(
    event,
    useRuntimeConfig(event),
    'POST',
    SIGN_IN_PATHS[body.method],
    body.input,
  );
  return issueSession(event, result.session);
});

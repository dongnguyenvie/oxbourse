import { defineEventHandler, readBody } from 'h3';
import {
  signInWithGoogle,
  signInWithPassword,
  signUpWithPassword,
  verifyEmailOtp,
} from '~/core/api/__generated__/server/auth/auth';
import { restoreAccount } from '~/core/api/__generated__/server/users/users';
import type { SessionResponse } from '~/core/api/__generated__/server/models';
import { WebErrorCode } from '~/core/api/api-errors';
import { callApi, issueSession, routeError } from '~/core/session/server/session-api';
import { SIGN_IN_METHODS, type SignInMethod, type SignInRequest } from '~/core/session/session-types';

/**
 * Sign-in methods and the generated function each one calls (ACC-10, ACC-13, ACC-103). The body's
 * `input` is untrusted JSON; the API validates it against the operation's input type.
 * `restore` takes the `restoreToken` from an `ACCOUNT_PENDING_DELETION` sign-in (ACC-103).
 */
const SIGN_IN: Record<SignInMethod, (input: never, options: RequestInit) => Promise<SessionResponse>> = {
  emailOtp: verifyEmailOtp,
  google: signInWithGoogle,
  password: signInWithPassword,
  passwordSignUp: signUpWithPassword,
  restore: restoreAccount,
};

/**
 * POST /api/session/sign-in — finishes a member sign-in (verified email OTP, Google token or email + password, ACC-199, ACC-200) through the matching API operation, keeps the refresh token in the cookie and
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

  const result = await callApi(event, (options) => SIGN_IN[body.method](body.input as never, options));
  return issueSession(event, result.session);
});

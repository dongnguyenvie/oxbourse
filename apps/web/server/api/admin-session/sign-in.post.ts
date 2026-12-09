import { defineEventHandler, readBody } from 'h3';
import { WebErrorCode } from '~/core/api/api-errors';
import type { SignInResult } from '~/core/api/__generated__/admin/models';
import type { AdminSignInBody } from '~/features/admin/session/admin-session-types';
import { callApi, routeError } from '~/core/session/server/session-api';
import { adminSignIn } from '~/core/api/__generated__/server/admin-auth/admin-auth';

/**
 * POST /api/admin-session/sign-in — the password step (ACC-81). Answers the
 * challenge for the TOTP step, or for enrolment on the first sign-in. No
 * session exists yet, so nothing is stored.
 */
export default defineEventHandler(async (event): Promise<SignInResult> => {
  const body = await readBody<Partial<AdminSignInBody> | undefined>(event);
  if (typeof body?.email !== 'string' || typeof body.password !== 'string') {
    throw routeError(400, WebErrorCode.INVALID_REQUEST);
  }
  return callApi(event, (options) =>
    adminSignIn({ email: body.email as string, password: body.password as string }, options),
  );
});

import { defineEventHandler, getQuery, readBody } from 'h3';
import { WebErrorCode } from '~/core/api/api-errors';
import { issueAdminSession } from '~/features/admin/session/server/admin-session-api';
import type { AdminChallengeBody } from '~/features/admin/session/admin-session-types';
import { callApi, routeError } from '~/core/session/server/session-api';
import { adminConfirmTotp, adminVerifyTotp } from '~/core/api/__generated__/server/admin-auth/admin-auth';

/**
 * POST /api/admin-session/verify?step=verify|confirm — the TOTP step (an enrolled admin
 * verifies, a first sign-in confirms the new authenticator). Takes
 * the challenge and a 6-digit or recovery code, keeps the refresh token in the
 * admin cookie and returns the access token (plus the recovery codes, once,
 * after enrolment).
 */
export default defineEventHandler(async (event) => {
  const step = getQuery(event).step === 'confirm' ? 'confirm' : 'verify';
  const body = await readBody<Partial<AdminChallengeBody> | undefined>(event);
  if (typeof body?.challengeId !== 'string' || typeof body.code !== 'string') {
    throw routeError(400, WebErrorCode.INVALID_REQUEST);
  }
  const payload = await callApi(event, (options) =>
    (step === 'confirm' ? adminConfirmTotp : adminVerifyTotp)(
      { challengeId: body.challengeId as string, code: body.code as string },
      options,
    ),
  );
  return issueAdminSession(event, payload);
});

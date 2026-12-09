import { defineEventHandler, readBody } from 'h3';
import { WebErrorCode } from '~/core/api/api-errors';
import type { AdminChallengeBody, AdminTotpSetup } from '~/features/admin/session/admin-session-types';
import { callRest, routeError } from '~/core/session/server/session-api';
import { useRuntimeConfig } from '#imports';

/** POST /api/admin-session/totp-setup — first sign-in: the otpauth URI to scan (ACC-82). */
export default defineEventHandler(async (event): Promise<AdminTotpSetup> => {
  const body = await readBody<Partial<AdminChallengeBody> | undefined>(event);
  if (typeof body?.challengeId !== 'string') {
    throw routeError(400, WebErrorCode.INVALID_REQUEST);
  }
  return callRest<AdminTotpSetup>(event, useRuntimeConfig(event), 'POST', '/v1/admin/auth/totp/setup', {
    challengeId: body.challengeId,
  });
});

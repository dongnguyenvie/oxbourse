/**
 * Shapes exchanged between the browser and the admin session routes
 * (server/api/admin-session/*). The refresh token never appears here.
 */
import type { Me, SignInResult, TotpSetup } from '~/core/api/__generated__/admin/models';

/** `AdminMe`: who is signed in and what their role allows (ADM-7). */
export type AdminProfile = Omit<Me, 'permissions'> & { permissions: string[] };

/** What the browser keeps in memory after sign-in or refresh. */
export interface AdminClientSession {
  accessToken: string;
  /** Access-token expiry, epoch milliseconds. */
  expiresAt: number;
  admin: AdminProfile;
  /** Only right after the authenticator was confirmed: shown once. */
  recoveryCodes: string[] | null;
}

/** The password step's answer: the challenge, and whether this is the first sign-in (ACC-82). */
export type AdminSignInChallenge = SignInResult;

/** The otpauth URI and secret to enrol the authenticator. */
export type AdminTotpSetup = TotpSetup;

/** Bodies of the admin session routes. */
export interface AdminSignInBody {
  email: string;
  password: string;
}

export interface AdminChallengeBody {
  challengeId: string;
  code?: string;
}

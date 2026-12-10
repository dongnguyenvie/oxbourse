/**
 * Shapes exchanged between the browser and the Nuxt session routes
 * (server/api/session/*). The refresh token never appears here: it only ever
 * travels between the session routes and the API, and sits in an httpOnly
 * cookie in between.
 */

/** What the browser keeps in memory after sign-in or refresh. */
export interface ClientSession {
  accessToken: string;
  /** Access-token expiry, epoch milliseconds. */
  expiresAt: number;
  userId: string;
  /** API `MemberStatus`, e.g. `ONBOARDING` sends the member to onboarding. */
  memberStatus: string;
  /** Account created by this sign-in. */
  isNewUser: boolean;
  /** The member must accept the current ToS / Privacy before anything else (ACC-27). */
  needsConsent: boolean;
}

/**
 * Sign-in methods (ACC-10, ACC-13, ACC-103, ACC-199, ACC-200). The API mutation behind each one is
 * typed in server/api/session/sign-in.post.ts; `restore` takes the `restoreToken` from an
 * `ACCOUNT_PENDING_DELETION` sign-in, `passwordSignUp` creates the account.
 */
export const SIGN_IN_METHODS = ['emailOtp', 'google', 'password', 'passwordSignUp', 'restore'] as const;

export type SignInMethod = (typeof SIGN_IN_METHODS)[number];

/** Body of POST /api/session/sign-in. `input` is the mutation input minus `device`. */
export interface SignInRequest {
  method: SignInMethod;
  input: Record<string, unknown>;
}

/** The session's device (ACC-33), sent with every sign-in. */
export interface SessionDevice {
  deviceId: string;
  platform: 'WEB';
  deviceName: string;
}

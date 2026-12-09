import * as SecureStore from 'expo-secure-store';
import type { AuthPayload } from '@/core/api/__generated__/models';
import { createStore } from '@/core/store';
import { loadDeviceId } from './device';
import { storageKey } from '@/core/brand';

const REFRESH_TOKEN_KEY = storageKey('refreshToken');
const MEMBER_KEY = storageKey('member');
/** Refresh ahead of time when the access token expires within this window. */
const EXPIRY_MARGIN_MS = 30_000;

type SessionStatus = 'loading' | 'signedOut' | 'signedIn';

/** What a sign-in or refresh mutation returns. */
type SessionTokens = Pick<AuthPayload, 'accessToken' | 'refreshToken'>;

/** The signed-in member as the last sign-in / refresh returned it; drives auth routing. */
export type SessionMember = Pick<AuthPayload['user'], 'id' | 'email' | 'name' | 'status'>;

/** Sign-in / refresh payload (ACC-90); `user` and `needsConsent` are absent on older callers. */
export type SessionPayload = SessionTokens & { user?: SessionMember; needsConsent?: boolean };

type MemberSnapshot = { member: SessionMember; needsConsent: boolean };

type State = {
  status: SessionStatus;
  /** In memory only; null while signed in means "refresh before the next call". */
  accessToken: string | null;
  accessTokenExpiresAt: number | null;
  /** Persisted with the refresh token so a cold start routes before the first refresh. */
  member: SessionMember | null;
  needsConsent: boolean;
};

const store = createStore<State>({
  status: 'loading',
  accessToken: null,
  accessTokenExpiresAt: null,
  member: null,
  needsConsent: false,
});
let ready: Promise<void> | null = null;

/** Reads `exp` from the JWT payload; the token is not verified here, the API does that. */
function readExpiry(token: string): number | null {
  try {
    const part = token.split('.')[1]!.replace(/-/g, '+').replace(/_/g, '/');
    const payload = JSON.parse(atob(part.padEnd(Math.ceil(part.length / 4) * 4, '=')));
    return typeof payload.exp === 'number' ? payload.exp * 1000 : null;
  } catch {
    // Not a JWT: treated as no expiry known.
    return null;
  }
}

function readSnapshot(raw: string): MemberSnapshot | null {
  try {
    return JSON.parse(raw) as MemberSnapshot;
  } catch {
    // A corrupt snapshot is the same as none.
    return null;
  }
}

function saveSnapshot(snapshot: MemberSnapshot) {
  return SecureStore.setItemAsync(MEMBER_KEY, JSON.stringify(snapshot));
}

export const sessionStore = {
  get: store.get,
  subscribe: store.subscribe,
  use: store.use,

  /** Loads the device id and any saved refresh token; safe to call many times. */
  bootstrap(): Promise<void> {
    ready ??= (async () => {
      await loadDeviceId();
      const [refreshToken, saved] = await Promise.all([
        SecureStore.getItemAsync(REFRESH_TOKEN_KEY),
        SecureStore.getItemAsync(MEMBER_KEY),
      ]);
      const snapshot = refreshToken && saved ? readSnapshot(saved) : null;
      // Signed in without an access token: the first API call refreshes, so start-up works offline.
      store.set({
        status: refreshToken ? 'signedIn' : 'signedOut',
        member: snapshot?.member ?? null,
        needsConsent: snapshot?.needsConsent ?? false,
      });
    })();
    return ready;
  },

  getRefreshToken: () => SecureStore.getItemAsync(REFRESH_TOKEN_KEY),

  /** True when signed in and the access token is missing or expires within 30 s. */
  needsRefresh() {
    const state = store.get();
    if (state.status !== 'signedIn') return false;
    if (!state.accessToken) return true;
    return state.accessTokenExpiresAt !== null && state.accessTokenExpiresAt - Date.now() < EXPIRY_MARGIN_MS;
  },

  async setTokens(payload: SessionPayload) {
    await SecureStore.setItemAsync(REFRESH_TOKEN_KEY, payload.refreshToken);
    const member = payload.user ?? store.get().member;
    const needsConsent = payload.needsConsent ?? store.get().needsConsent;
    if (member) await saveSnapshot({ member, needsConsent });
    store.set({
      status: 'signedIn',
      accessToken: payload.accessToken,
      accessTokenExpiresAt: readExpiry(payload.accessToken),
      member,
      needsConsent,
    });
  },

  /** Local update after `acceptConsent` or an onboarding / status change. */
  async updateMember(next: { member?: SessionMember; needsConsent?: boolean }) {
    const member = next.member ?? store.get().member;
    const needsConsent = next.needsConsent ?? store.get().needsConsent;
    if (member) await saveSnapshot({ member, needsConsent });
    store.set({ member, needsConsent });
  },

  async clear() {
    await Promise.all([
      SecureStore.deleteItemAsync(REFRESH_TOKEN_KEY),
      SecureStore.deleteItemAsync(MEMBER_KEY),
    ]);
    store.set({
      status: 'signedOut',
      accessToken: null,
      accessTokenExpiresAt: null,
      member: null,
      needsConsent: false,
    });
  },
};

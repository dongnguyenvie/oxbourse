import {
  deleteAccount as deleteAccountRequest,
  me,
  myIdentities,
  unlinkIdentity as unlinkRequest,
} from '~/core/api/__generated__/member/users/users';
import {
  mySessions,
  revokeSession as revokeRequest,
  signOutEverywhere as everywhereRequest,
} from '~/core/api/__generated__/member/auth/auth';
import type { MemberIdentity, MemberSession, MyAccount } from '~/core/api/__generated__/member/models';
import { errorFailure, type ActionResult, type ApiFailure } from '~/core/api/api-errors';
import { signOut } from '~/core/session/session';
import { useStepUp } from '~/features/auth';
import { ref } from 'vue';

/** The account page's data: the member, their sign-in methods and their sessions. */
export interface SettingsAccount {
  me: MyAccount;
  identities: MemberIdentity[];
  sessions: MemberSession[];
}

/**
 * Account settings (ACC-20..22, ACC-35..38, ACC-60): email, sign-in methods,
 * sessions, sign out everywhere and delete. The last action's failure is kept
 * so the page can show it next to the control that failed.
 */
export function useAccountSettings() {
  const account = ref<SettingsAccount | null>(null);
  const loadFailure = ref<ApiFailure | null>(null);
  const failure = ref<ApiFailure | null>(null);
  const loading = ref(false);
  const deleting = ref(false);

  async function refresh(): Promise<ApiFailure | null> {
    loadFailure.value = null;
    loading.value = true;
    try {
      const [mine, identities, sessions] = await Promise.all([me(), myIdentities(), mySessions()]);
      account.value = {
        me: mine.me,
        identities: identities.identities ?? [],
        sessions: sessions.sessions ?? [],
      };
      return null;
    } catch (e) {
      loadFailure.value = errorFailure(e);
      return loadFailure.value;
    } finally {
      loading.value = false;
    }
  }

  async function run(exec: () => Promise<unknown>): Promise<ApiFailure | null> {
    failure.value = null;
    try {
      await exec();
    } catch (e) {
      failure.value = errorFailure(e);
    }
    return failure.value;
  }

  const { withStepUp } = useStepUp();
  /** SEC-9: unlinking asks for the step-up code when the API wants it. */
  const unlinkIdentity = async (id: string) =>
    (await run(() => withStepUp(() => unlinkRequest(id)))) ?? refresh();
  const revokeSession = async (id: string) => (await run(() => revokeRequest(id))) ?? refresh();

  /** ACC-38: every session ends, this one included, so the browser signs out too. */
  async function signOutEverywhere(): Promise<ApiFailure | null> {
    const failed = await run(() => everywhereRequest());
    if (!failed) await signOut();
    return failed;
  }

  /** ACC-60 / ACC-104: hands back the purge date; the sessions are gone, so the browser signs out. */
  async function deleteAccount(reason: string): Promise<ActionResult<string>> {
    failure.value = null;
    const trimmed = reason.trim();
    deleting.value = true;
    try {
      const data = await deleteAccountRequest(trimmed ? { reason: trimmed } : {});
      await signOut();
      return { data: data.deletion.purgeAt, failure: null };
    } catch (e) {
      failure.value = errorFailure(e);
      return { data: null, failure: failure.value };
    } finally {
      deleting.value = false;
    }
  }

  return {
    account,
    loadFailure,
    failure,
    loading,
    deleting,
    refresh,
    unlinkIdentity,
    revokeSession,
    signOutEverywhere,
    deleteAccount,
  };
}

export type AccountSettingsState = ReturnType<typeof useAccountSettings>;

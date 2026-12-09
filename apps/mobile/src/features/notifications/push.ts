import AsyncStorage from '@react-native-async-storage/async-storage';
import Constants from 'expo-constants';
import * as Device from 'expo-device';
import * as Notifications from 'expo-notifications';
import i18n from 'i18next';
import { Platform } from 'react-native';
import { attempt } from '@/core/api';
import { getClientInfo } from '@/core/session';
import { AnalyticsEvent, ignoreError, reportError, track } from '@/core/observability';
import { registerPushToken, unregisterPushToken } from '@/core/api/__generated__/notifications/notifications';
import { storageKey } from '@/core/brand';

/** Push `data` as the API sends it (notifications.md, API). */
export type PushData = {
  type?: 'new_message';
  conversationId?: string;
  url?: string;
};

export type PushPermission = 'granted' | 'undetermined' | 'denied';

const PROMPTED_KEY = storageKey('pushPrompted');

const projectId: string | undefined =
  Constants.expoConfig?.extra?.eas?.projectId ?? Constants.easConfig?.projectId;

/** The conversation on screen; its message pushes show no banner (NTF-2 covers the server side). */
let activeConversationId: string | null = null;
export const setActiveConversation = (id: string | null) => {
  activeConversationId = id;
};

/** The token this device last registered, so sign-out can unregister it. */
let registeredToken: string | null = null;

/** Foreground handler and Android channels; call once at start. */
export function setUpNotifications() {
  Notifications.setNotificationHandler({
    handleNotification: async (notification) => {
      const data = notification.request.content.data as PushData | undefined;
      const viewing = !!data?.conversationId && data.conversationId === activeConversationId;
      return {
        shouldShowBanner: !viewing,
        shouldShowList: !viewing,
        shouldPlaySound: !viewing,
        shouldSetBadge: true,
      };
    },
  });
  void createChannels();
}

/** Android channel id the API uses: `messages`. */
async function createChannels() {
  if (Platform.OS !== 'android') return;
  await Promise.all([
    Notifications.setNotificationChannelAsync('messages', {
      name: i18n.t('notifications.channels.messages'),
      importance: Notifications.AndroidImportance.HIGH,
    }),
  ]).catch((e) => reportError(e, 'notifications.channels'));
}

export async function readPushPermission(): Promise<PushPermission> {
  const p = await Notifications.getPermissionsAsync();
  if (p.granted || p.ios?.status === Notifications.IosAuthorizationStatus.PROVISIONAL) return 'granted';
  return p.canAskAgain ? 'undetermined' : 'denied';
}

/** Asks the OS once and reports the answer (ENG funnel `push_permission_result`). */
export async function requestPushPermission(): Promise<PushPermission> {
  await markPrompted();
  const p = await Notifications.requestPermissionsAsync();
  const granted = p.granted || p.ios?.status === Notifications.IosAuthorizationStatus.PROVISIONAL;
  track(AnalyticsEvent.PUSH_PERMISSION_RESULT, { result: granted ? 'granted' : 'denied' });
  if (granted) return 'granted';
  return p.canAskAgain ? 'undetermined' : 'denied';
}

/** "Not now" on the pre-prompt (NTF-11); Settings can still turn push on later. */
export async function skipPushPrompt() {
  await markPrompted();
  track(AnalyticsEvent.PUSH_PERMISSION_RESULT, { result: 'skipped' });
}

export async function wasPrompted() {
  return (
    (await AsyncStorage.getItem(PROMPTED_KEY).catch(
      ignoreError('storage unavailable: treated as not prompted'),
    )) === 'true'
  );
}

function markPrompted() {
  return AsyncStorage.setItem(PROMPTED_KEY, 'true').catch(
    ignoreError('storage unavailable: may prompt again'),
  );
}

/** Push needs a real device and an EAS project id; simulators and unconfigured dev builds skip it. */
export const pushSupported = () => Device.isDevice && !!projectId;

/** NTF-7: with the OS permission, sends this device's Expo token to the API. Safe to call often. */
export async function registerPush() {
  if (!pushSupported() || (await readPushPermission()) !== 'granted') return;
  const { data: token } = await Notifications.getExpoPushTokenAsync({ projectId });
  const { deviceId, platform } = getClientInfo();
  const { ok } = await attempt(() => registerPushToken({ token, deviceId, platform }));
  if (ok) registeredToken = token;
}

/** NTF-9: before sign-out, removes this device's token; the API also drops it with the session. */
export async function unregisterPush() {
  const token = registeredToken;
  registeredToken = null;
  await Promise.all([
    Notifications.setBadgeCountAsync(0),
    Notifications.dismissAllNotificationsAsync(),
  ]).catch(ignoreError('badge or tray not supported'));
  if (!token) return;
  await unregisterPushToken({ token }).catch((e) => reportError(e, 'notifications.unregister'));
}

/** NTF-5: the app clears the badge once the member looks at their chats. */
export function clearBadge() {
  void Notifications.setBadgeCountAsync(0).catch(ignoreError('badge not supported'));
}

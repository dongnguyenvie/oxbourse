import { useCallback, useEffect, useState } from 'react';
import { AppState } from 'react-native';
import { readPushPermission, registerPush, requestPushPermission, type PushPermission } from '../push';
import { reportError } from '@/core/observability';

/** The OS permission, re-read when the app returns from the OS settings. */
export function usePushPermission() {
  const [permission, setPermission] = useState<PushPermission | null>(null);
  const refresh = useCallback(() => readPushPermission().then(setPermission, () => setPermission(null)), []);

  useEffect(() => {
    void refresh();
    const sub = AppState.addEventListener('change', (state) => state === 'active' && void refresh());
    return () => sub.remove();
  }, [refresh]);

  const request = useCallback(async () => {
    const next = await requestPushPermission();
    setPermission(next);
    if (next === 'granted') await registerPush().catch((e) => reportError(e, 'notifications.register'));
  }, []);

  return { permission, request };
}

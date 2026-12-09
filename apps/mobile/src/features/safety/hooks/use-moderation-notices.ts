import { useCallback, useEffect, useRef, useState } from 'react';
import { AppState } from 'react-native';
import { attempt, ok, usePending, type Result } from '@/core/api';
import {
  acknowledgeModerationNotice,
  myModerationNotices,
} from '@/core/api/__generated__/moderation/moderation';

type Notice = { id: string; createdAt: string };

/**
 * MOD-36..38: the moderator warnings not yet acknowledged, checked on open and on every foreground;
 * a failed check keeps what is shown and the next foreground retries.
 */
export function useModerationNotices() {
  const [notices, setNotices] = useState<Notice[]>([]);
  const { pending, track } = usePending();
  const inFlight = useRef(false);

  const reload = useCallback(async () => {
    if (inFlight.current) return;
    inFlight.current = true;
    const result = await attempt(myModerationNotices);
    inFlight.current = false;
    if (result.ok) setNotices((result.value.notices ?? []).map(({ id, createdAt }) => ({ id, createdAt })));
  }, []);

  useEffect(() => {
    void reload();
    const sub = AppState.addEventListener('change', (next) => next === 'active' && void reload());
    return () => sub.remove();
  }, [reload]);

  const acknowledge = (id: string): Promise<Result> =>
    track(async () => {
      const result = await attempt(() => acknowledgeModerationNotice(id));
      if (!result.ok) return result;
      setNotices((list) => list.filter((n) => n.id !== id));
      return ok();
    });

  return { current: notices[0] ?? null, acknowledge, pending };
}

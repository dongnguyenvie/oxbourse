import { useEffect, useRef } from 'react';
import { onRealtime, type RealtimeEvent, type RealtimeEventType } from './realtime';

type EventOf<T extends RealtimeEventType> = Extract<RealtimeEvent, { type: T }>;

/**
 * Calls `onEvent` for every realtime event of `type`, outside render (a handler that touches a store
 * or another component's state must not run in a render phase). `pause` detaches the listener.
 */
export function useRealtimeEvent<T extends RealtimeEventType>(
  type: T,
  onEvent: (event: EventOf<T>) => void,
  pause = false,
) {
  const latest = useRef(onEvent);
  useEffect(() => {
    latest.current = onEvent;
  });
  useEffect(() => {
    if (pause) return;
    return onRealtime(type, (event) => latest.current(event));
  }, [type, pause]);
}

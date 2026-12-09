import { useCallback, useRef, useState } from 'react';

/**
 * The `pending` flag of a mutation hook (ENG-371): `track(work)` keeps it true until `work` and its
 * follow-up (a reload, a store patch, a session write) settle, so a hook never hand-rolls a busy flag.
 */
export function usePending() {
  const running = useRef(0);
  const [pending, setPending] = useState(false);
  const track = useCallback(async <T>(work: () => Promise<T>): Promise<T> => {
    running.current += 1;
    setPending(true);
    try {
      return await work();
    } finally {
      running.current -= 1;
      if (running.current === 0) setPending(false);
    }
  }, []);
  return { pending, track };
}

import { onScopeDispose, readonly, shallowRef } from 'vue';
import { createFrameThrottle } from '~/shared/utils/frame-throttle';

/**
 * XUI-31: a ref a stream may write as often as it likes; readers see the newest value at most once
 * per throttle interval. `reset` takes effect at once (a change of market).
 */
export function useThrottledRef<T>(initial: T) {
  const shown = shallowRef<T>(initial);
  let latest = initial;
  const throttle = createFrameThrottle(() => {
    shown.value = latest;
  });
  onScopeDispose(throttle.cancel);

  function set(value: T) {
    if (value === latest) return;
    latest = value;
    throttle.schedule();
  }

  function reset(value: T) {
    throttle.cancel();
    latest = value;
    shown.value = value;
  }

  return { value: readonly(shown), set, reset };
}

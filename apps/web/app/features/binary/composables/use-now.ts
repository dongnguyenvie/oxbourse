import { onBeforeUnmount, onMounted, ref } from 'vue';

/** A clock that ticks every `intervalMs` in the browser, for countdowns (XUI-3). */
export function useNow(intervalMs = 250) {
  const now = ref(Date.now());
  let timer: ReturnType<typeof setInterval> | null = null;
  onMounted(() => {
    now.value = Date.now();
    timer = setInterval(() => (now.value = Date.now()), intervalMs);
  });
  onBeforeUnmount(() => {
    if (timer) clearInterval(timer);
  });
  return now;
}

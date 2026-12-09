import { useFormat } from '~/shared/composables/use-format';

/** "3 hours ago" for queue ages, in the admin's UI language. `—` for a missing value. */
export function useQueueAge() {
  const fmt = useFormat();
  return (value: string | null | undefined) => fmt.relative(value) || '—';
}

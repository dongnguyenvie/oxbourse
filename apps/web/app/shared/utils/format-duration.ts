/**
 * `m:ss`, or `h:mm:ss` from one hour. `hours: false` keeps counting minutes
 * past the hour and `padMinutes` gives `mm:ss` (a call's length, CHA-114).
 * `round: 'up'` suits a countdown or what is left of a clip: it reads `0:00`
 * only at the very end.
 */
export function formatDuration(
  ms: number,
  options: { hours?: boolean; padMinutes?: boolean; round?: 'up' | 'down' } = {},
): string {
  const { hours = true, padMinutes = false, round = 'down' } = options;
  const total = Math.max(0, round === 'up' ? Math.ceil(ms / 1000) : Math.floor(ms / 1000));
  const h = hours ? Math.floor(total / 3600) : 0;
  const m = Math.floor((total - h * 3600) / 60);
  const s = String(total % 60).padStart(2, '0');
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${s}`;
  return `${padMinutes ? String(m).padStart(2, '0') : m}:${s}`;
}

// Pre-configured dayjs instance with commonly used plugins
import dayjs from 'dayjs';
import utc from 'dayjs/plugin/utc';
import timezone from 'dayjs/plugin/timezone';
import isBetween from 'dayjs/plugin/isBetween';
import isSameOrBefore from 'dayjs/plugin/isSameOrBefore';
import isSameOrAfter from 'dayjs/plugin/isSameOrAfter';
import duration from 'dayjs/plugin/duration';
import customParseFormat from 'dayjs/plugin/customParseFormat';
import relativeTime from 'dayjs/plugin/relativeTime';

dayjs.extend(utc);
dayjs.extend(timezone);
dayjs.extend(isBetween);
dayjs.extend(isSameOrBefore);
dayjs.extend(isSameOrAfter);
dayjs.extend(duration);
dayjs.extend(customParseFormat);
dayjs.extend(relativeTime);

/**
 * Each dayjs plugin augments the `dayjs` module with its own methods, but tsc
 * elides a plugin import from the emitted `.d.ts` unless something references
 * it in type position. Without this, consumers of `@repo/core` get the instance
 * at runtime and lose `dayjs.utc()` at compile time — so the apps do not need
 * their own `dayjs` dependency just to see the types.
 */
export type DayjsPlugins = [
  typeof utc,
  typeof timezone,
  typeof isBetween,
  typeof isSameOrBefore,
  typeof isSameOrAfter,
  typeof duration,
  typeof customParseFormat,
  typeof relativeTime,
];

export default dayjs;
export { dayjs };

/**
 * Rules of the copy screens with no runtime import, so `apps/web/tests` runs them under plain
 * Node (XUI-20, XUI-21).
 */

/**
 * The sign of a decimal string such as a position's `unrealizedPnl` (`-12.345`), read from the
 * text: a decimal is not a minor-unit integer and never goes through `BigInt` or `Number` (XUI-7).
 */
export function decimalTrend(value: string | null | undefined): 'up' | 'down' | 'flat' {
  if (!value || /^-?0+(\.0+)?$/.test(value)) return 'flat';
  return value.startsWith('-') ? 'down' : 'up';
}

// CPY-13: why copying stopped; a reason without its own text shows the generic one.
const STOP_REASONS = ['max_loss'] as const;

/** The i18n key of a copy wallet's `stopReason` (XUI-20). */
export function stopReasonKey(reason: string): string {
  return (STOP_REASONS as readonly string[]).includes(reason) ? reason : 'unknown';
}

interface Page<T> {
  data?: T[] | null;
  pageInfo: { hasNextPage: boolean; endCursor?: string | null };
}

/** Every row of a list, page after page, for a total that must cover all of them (XUI-21). */
export async function allPages<T>(fetchPage: (after: string | null) => Promise<Page<T>>): Promise<T[]> {
  const rows: T[] = [];
  let after: string | null = null;
  do {
    const page: Page<T> = await fetchPage(after);
    rows.push(...(page.data ?? []));
    after = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
  } while (after);
  return rows;
}

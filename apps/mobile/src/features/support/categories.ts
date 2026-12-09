import { SupportCategory } from '@repo/core';

/** Form order; `SAFETY` shows a pointer to the report flow (APP-20). */
export const SUPPORT_CATEGORIES = [
  SupportCategory.ACCOUNT,
  SupportCategory.BILLING,
  SupportCategory.SAFETY,
  SupportCategory.BUG,
  SupportCategory.FEEDBACK,
  SupportCategory.OTHER,
] as const satisfies readonly SupportCategory[];

export function isSupportCategory(value: unknown): value is SupportCategory {
  return typeof value === 'string' && (SUPPORT_CATEGORIES as readonly string[]).includes(value);
}

import { legalDocument } from '~/core/api/__generated__/member/appconfig/appconfig';
import { errorFailure } from '~/core/api/api-errors';
import type { LegalDocumentType, Locale } from '@repo/core';

/**
 * WEB-10, WEB-12c: the published document of a type in a locale, or null when none is published.
 * Throws the `ApiFailure` on failure, for `useAsyncData` to hold as its error.
 */
export async function fetchLegalDocument(type: LegalDocumentType, locale: Locale) {
  try {
    const { document } = await legalDocument(type, { locale });
    return document ?? null;
  } catch (error) {
    throw errorFailure(error);
  }
}

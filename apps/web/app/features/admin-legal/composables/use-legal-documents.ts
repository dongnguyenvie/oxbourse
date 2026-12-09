import type { LegalDocumentType, Locale } from '@repo/core';
import {
  adminLegalDocument,
  adminPublishLegalDocument,
} from '~/core/api/__generated__/admin/admin-appconfig/admin-appconfig';
import type {
  AdminPublishLegalDocumentInputBody,
  LegalDocument,
} from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { LEGAL_LOCALES, LEGAL_TYPES } from '../legal-options';
import { ref } from 'vue';

export type LegalDocumentRow = LegalDocument;

const key = (type: LegalDocumentType, locale: Locale) => `${type}:${locale}`;

/**
 * Current legal document per type and locale (APP-8, APP-8a). The public read
 * falls back to English, so a fallback answer counts as "not published" for
 * that locale.
 */
export function useLegalDocuments() {
  const documents = ref<Record<string, LegalDocumentRow | null>>({});
  const loading = ref(true);
  const publishing = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    const results = await Promise.all(
      LEGAL_TYPES.flatMap((type) =>
        LEGAL_LOCALES.map(async (locale) => ({
          type,
          locale,
          result: await adminCall(() => adminLegalDocument(type, { locale })),
        })),
      ),
    );
    loading.value = false;
    failure.value = results.find(({ result }) => result.failure)?.result.failure ?? null;
    const next: Record<string, LegalDocumentRow | null> = {};
    for (const { type, locale, result } of results) {
      const doc = result.failure ? null : result.data.document;
      next[key(type, locale)] = doc && doc.locale === locale ? doc : null;
    }
    documents.value = next;
  }

  const current = (type: LegalDocumentType, locale: Locale) => documents.value[key(type, locale)] ?? null;

  async function publish(input: AdminPublishLegalDocumentInputBody): Promise<ApiFailure | null> {
    publishing.value = true;
    const result = await adminCall(() => adminPublishLegalDocument(input));
    publishing.value = false;
    failure.value = result.failure;
    if (result.failure) return result.failure;
    documents.value = {
      ...documents.value,
      [key(input.type as LegalDocumentType, input.locale as Locale)]: result.data.document,
    };
    return null;
  }

  return { loading, publishing, failure, refresh, current, publish };
}

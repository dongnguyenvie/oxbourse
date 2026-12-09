import { useTranslation } from 'react-i18next';
import { readApiError } from '@/core/api';
import { useLegalDocument as useLegalDocumentQuery } from '@/core/api/__generated__/appconfig/appconfig';
import { LEGAL_TYPE, type LegalDocument } from '../documents';

/** APP-9, APP-13: the published document in the app language (English fallback); `document` null when none is published. */
export function useLegalDocument(document: LegalDocument) {
  const { i18n } = useTranslation();
  const query = useLegalDocumentQuery(
    LEGAL_TYPE[document],
    { locale: i18n.language === 'vi' ? 'vi' : 'en' },
    { query: { staleTime: Infinity } },
  );
  const data = query.data;
  return {
    document: data?.document ?? null,
    loading: query.isPending,
    error: !data && query.error ? readApiError(query.error) : null,
    reload: () => query.refetch(),
  };
}

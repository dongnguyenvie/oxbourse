import { useLegalDocumentVersions } from '@/core/api/__generated__/appconfig/appconfig';

/** APP-11: the current version of each legal document, for the re-consent screen; empty until it loads. */
export function useLegalVersions() {
  const { data } = useLegalDocumentVersions({ query: { staleTime: 0 } });
  return data?.versions ?? [];
}

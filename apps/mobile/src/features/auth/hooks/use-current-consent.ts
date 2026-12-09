import { useCallback } from 'react';
import { attempt, type ConsentInput } from '@/core/api';
import { legalDocumentVersions } from '@/core/api/__generated__/appconfig/appconfig';

/** The API's version for a document nobody has published yet (app-config `UNPUBLISHED_LEGAL_VERSION`). */
const UNPUBLISHED = '1';

/** Current Terms / Privacy versions, sent with sign-in and `acceptConsent` (ACC-25, APP-10). */
export function useCurrentConsent() {
  return useCallback(async (): Promise<ConsentInput> => {
    const result = await attempt(() => legalDocumentVersions());
    const versions = result.ok ? (result.value.versions ?? []) : [];
    const find = (type: 'TERMS' | 'PRIVACY') => versions.find((v) => v.type === type)?.version ?? UNPUBLISHED;
    return { termsVersion: find('TERMS'), privacyVersion: find('PRIVACY') };
  }, []);
}

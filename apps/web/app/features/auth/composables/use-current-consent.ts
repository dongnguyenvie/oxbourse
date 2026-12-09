import { legalDocumentVersions } from '~/core/api/__generated__/member/appconfig/appconfig';
import type { ConsentInput } from '~/core/api/__generated__/member/models';
import { LegalDocumentType } from '@repo/core';

/** The API's version for a document nobody has published yet (ACC-121). */
const UNPUBLISHED = '1';

/**
 * Current Terms / Privacy versions, fetched fresh each time: sent with every
 * sign-in (ACC-25, ACC-120) and with `acceptConsent`. Call `get()` from handlers.
 */
export function useCurrentConsent() {
  async function get(): Promise<ConsentInput> {
    const data = await legalDocumentVersions();
    const find = (type: LegalDocumentType) =>
      data.versions?.find((v) => v.type === type)?.version ?? UNPUBLISHED;
    return { termsVersion: find(LegalDocumentType.TERMS), privacyVersion: find(LegalDocumentType.PRIVACY) };
  }

  return { get };
}

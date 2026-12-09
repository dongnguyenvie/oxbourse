import { LegalDocumentType, Locale } from '@repo/core';

export const LEGAL_TYPES = [
  LegalDocumentType.TERMS,
  LegalDocumentType.PRIVACY,
  LegalDocumentType.COMMUNITY_GUIDELINES,
] as const;

export const LEGAL_LOCALES = [Locale.EN, Locale.VI] as const;

/** Publishing a new Terms or Privacy version makes every member accept again (APP-11). */
export const RECONSENT_TYPES: readonly LegalDocumentType[] = [
  LegalDocumentType.TERMS,
  LegalDocumentType.PRIVACY,
];

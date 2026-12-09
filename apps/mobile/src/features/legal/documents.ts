import { router } from 'expo-router';
import { LegalDocumentType } from '@repo/core';
import { routes } from '@/core/navigation/routes';

/** Route slugs, the same as the web pages (`/terms`, `/privacy`, `/community-guidelines`). */
const LEGAL_DOCUMENTS = ['terms', 'privacy', 'community-guidelines'] as const;
export type LegalDocument = (typeof LEGAL_DOCUMENTS)[number];

export const LEGAL_TYPE: Record<LegalDocument, LegalDocumentType> = {
  terms: LegalDocumentType.TERMS,
  privacy: LegalDocumentType.PRIVACY,
  'community-guidelines': LegalDocumentType.COMMUNITY_GUIDELINES,
};

export function isLegalDocument(value: unknown): value is LegalDocument {
  return typeof value === 'string' && (LEGAL_DOCUMENTS as readonly string[]).includes(value);
}

/** Slug of a link that points at one of our legal pages (`/privacy`, `https://…/vi/terms`), else null. */
export function legalSlugFromUrl(url: string): LegalDocument | null {
  const path = url
    .replace(/^[a-z]+:\/\/[^/]+/i, '')
    .replace(/[?#].*$/, '')
    .replace(/\/+$/, '');
  const slug = path.split('/').pop();
  return path.startsWith('/') && isLegalDocument(slug) ? slug : null;
}

/** Opens a legal document in the app (APP-9); public, so it works signed in or out. */
export function openLegal(document: LegalDocument) {
  router.push(routes.legal(document));
}

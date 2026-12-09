/** How a member signs in. */
export enum AuthProvider {
  EMAIL = 'EMAIL',
  GOOGLE = 'GOOGLE',
  APPLE = 'APPLE',
  PHONE = 'PHONE',
  FACEBOOK = 'FACEBOOK',
}

/** What a client sends to `signInWithFacebook` (ACC-170): a Graph access token or an iOS Limited Login OIDC token. */
export enum FacebookTokenKind {
  ACCESS_TOKEN = 'ACCESS_TOKEN',
  LIMITED_LOGIN = 'LIMITED_LOGIN',
}

export enum DevicePlatform {
  IOS = 'IOS',
  ANDROID = 'ANDROID',
  WEB = 'WEB',
}

/** APP-8: legal documents that carry a published version. Community Guidelines are never accepted separately (APP-12). */
export enum LegalDocumentType {
  TERMS = 'TERMS',
  PRIVACY = 'PRIVACY',
  COMMUNITY_GUIDELINES = 'COMMUNITY_GUIDELINES',
}

/** Legal documents a member consents to: the subset of LegalDocumentType with the same values. */
export enum ConsentDocument {
  TERMS = LegalDocumentType.TERMS,
  PRIVACY = LegalDocumentType.PRIVACY,
}

/** Member lifecycle, see specs/boilerplate/accounts.md "Member status". */
export enum MemberStatus {
  ONBOARDING = 'ONBOARDING',
  ACTIVE = 'ACTIVE',
  PAUSED = 'PAUSED',
  HIDDEN = 'HIDDEN',
  SUSPENDED = 'SUSPENDED',
  BANNED = 'BANNED',
  DELETED = 'DELETED',
}

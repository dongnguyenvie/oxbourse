/**
 * File vocabularies stored in the database and exposed in the OpenAPI document. Centralised
 * because the API writes the rows and the clients build uploads from the same
 * closed sets.
 */

export enum FileStatus {
  PENDING = 'PENDING',
  UPLOADED = 'UPLOADED',
  ATTACHED = 'ATTACHED',
  DELETED = 'DELETED',
}

export enum FileFeatureType {
  PROFILE_PHOTO = 'PROFILE_PHOTO',
  CHAT_PHOTO = 'CHAT_PHOTO',
  /** APP-15: a screenshot on a support request; never public, image ≤ 5 MB. */
  SUPPORT_SCREENSHOT = 'SUPPORT_SCREENSHOT',
}

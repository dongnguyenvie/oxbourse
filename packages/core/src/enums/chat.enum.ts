/**
 * Chat vocabularies (chat.md).
 * Stored as strings in the database and exposed as OpenAPI string enums by the API.
 */

/** CHA-5: one type per message. */
export enum MessageKind {
  TEXT = 'TEXT',
  PHOTO = 'PHOTO',
}

/** CHA-11 as the sender sees it. `delivered` is Later (see chat.md CHA-11). */
export enum MessageStatus {
  SENDING = 'SENDING',
  SENT = 'SENT',
  READ = 'READ',
}

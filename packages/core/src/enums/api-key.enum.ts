/**
 * API key vocabularies. Stored as strings in the database; the Rust API mirrors them in enums.rs.
 */

/** API key scope (XAP-3); WITHDRAW is never granted in v1. */
export enum ApiKeyScope {
  READ = 'READ',
  TRADE = 'TRADE',
}

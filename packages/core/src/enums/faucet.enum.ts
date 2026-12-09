/**
 * Faucet vocabularies. Stored as strings in the database; the Rust API mirrors them in enums.rs.
 */

/** FCT-23: who issued a faucet grant: the member's own top-up (FCT-10) or staff (FCT-20). */
export enum FaucetGrantSource {
  MEMBER = 'MEMBER',
  STAFF = 'STAFF',
}

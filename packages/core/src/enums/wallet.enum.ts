/**
 * Wallet vocabularies. Stored as strings in the database; the Rust API mirrors them in enums.rs.
 */

/** WAL-21: the state of a withdrawal; REJECTED and FAILED release the hold. */
export enum WithdrawalStatus {
  REQUESTED = 'REQUESTED',
  APPROVED = 'APPROVED',
  SIGNING = 'SIGNING',
  BROADCAST = 'BROADCAST',
  CONFIRMED = 'CONFIRMED',
  REJECTED = 'REJECTED',
  FAILED = 'FAILED',
}

/** WAL-26: why a withdrawal waits for staff review. */
export enum WithdrawalRiskFlag {
  NEW_ACCOUNT = 'NEW_ACCOUNT',
  SECURITY_CHANGE = 'SECURITY_CHANGE',
  UNTRADED_DEPOSIT = 'UNTRADED_DEPOSIT',
}

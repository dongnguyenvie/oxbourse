/** BIN-18: where a binary round is in its life; it only moves forward (BIN-19). */
export enum BinaryRoundStatus {
  SCHEDULED = 'scheduled',
  OPEN = 'open',
  LOCKED = 'locked',
  SETTLING = 'settling',
  SETTLED = 'settled',
  VOID = 'void',
}

/** BIN-18: a stake's state; every value but `open` is final (BIN-23). */
export enum BinaryOrderStatus {
  OPEN = 'open',
  WON = 'won',
  LOST = 'lost',
  TIE = 'tie',
  VOID = 'void',
}

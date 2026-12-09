//! Job names of the binary module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

/// `binary.advance-rounds`: scheduled every second (UTC), no payload; opens, locks and moves
/// rounds to settling on the index (BIN-2, BIN-3, BIN-14), then settles them (BIN-12, BIN-23).
pub const ADVANCE_ROUNDS: &str = "binary.advance-rounds";

/// The id of the `advance-rounds` schedule (ENG-486).
pub const ADVANCE_ROUNDS_SCHEDULE: &str = "binary.advance-rounds-schedule";

/// Every second: a round locks or settles within a second of its boundary's tick (BIN-3).
pub const ADVANCE_ROUNDS_CRON: &str = "* * * * * *";

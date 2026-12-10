//! Job names of the files module (`<module>.<job-kebab>`, ENG-588) and their payloads (ENG-588).

/// `files.cleanup-orphans`: scheduled (`0 * * * *`, UTC), no payload.
pub const CLEANUP_ORPHANS: &str = "files.cleanup-orphans";

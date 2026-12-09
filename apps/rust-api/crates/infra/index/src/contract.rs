//! Shared driver suite (feature `contract`): every [`crate::IndexLog`] driver runs the same cases.
//! Skipped stubs until the test ticket (ENG-441, OXB-4.9).

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: an appended tick is read back by first_at_or_after and latest"]
    fn append_then_read() {}

    #[test]
    #[ignore = "test ticket: a tick appended twice is stored once"]
    fn append_is_idempotent() {}
}

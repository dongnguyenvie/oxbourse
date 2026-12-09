//! Shared driver suite (feature `contract`): every driver of `oxb_infra_feeds` runs the same cases.
//! Skipped stubs until the test ticket (ENG-441).

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: a driver yields ticks in order, then ends or fails with FeedError"]
    fn yields_ticks() {}
}

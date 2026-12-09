//! Shared driver suite (feature `contract`): every driver of `oxb_infra_signer` runs the same cases.
//! Skipped stubs until the test ticket (ENG-441).

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: ping succeeds on a fresh driver"]
    fn ping_succeeds() {}
}

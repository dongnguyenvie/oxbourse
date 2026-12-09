//! The auth module offers the subscriptions module a device read
//! (`AuthModule::subscriptions_reads`), but the subscriptions module consumes none:
//! `subscriptions` declares no auth consumer (its only provider is the users `Accounts`,
//! `adapters/subscriptions_users.rs`). Nothing to adapt.

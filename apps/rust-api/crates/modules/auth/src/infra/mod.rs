//! The sqlx repository of the auth module.

pub mod idp;
pub mod platforms;
mod store;

pub use store::PgStore;

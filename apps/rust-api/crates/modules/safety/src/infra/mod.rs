//! The sqlx repository of the safety module.

mod store;
#[cfg(test)]
pub(crate) mod testsql;

pub use store::PgStore;

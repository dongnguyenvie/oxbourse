//! The sqlx repository of the module.

mod store;
#[cfg(test)]
pub(crate) mod testsql;

pub use store::PgStore;

//! The sqlx repository of the auth module.

mod apple_grants;
pub mod idp;
pub mod platforms;
mod store;

pub use store::PgStore;

/// A driver failure for the fakes of `app` tests, which may not name the driver (ENG-582).
#[cfg(test)]
pub(crate) fn db_failure() -> oxb_kernel_db::DbError {
    oxb_kernel_db::DbError::from_sqlx(sqlx::Error::PoolTimedOut)
}

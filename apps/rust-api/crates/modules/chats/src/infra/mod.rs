//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582).

mod admin_counts;
mod chats_retention;
mod export;
mod store;
#[cfg(test)]
pub(crate) mod testsql;

pub use store::PgChats;

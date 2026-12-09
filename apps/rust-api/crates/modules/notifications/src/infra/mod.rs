//! The sqlx repository (runtime queries, `FromRow`, no `query!` macros, ENG-582).

mod campaigns;
mod consents;
mod deliveries;
mod store;

pub use store::PgStore;

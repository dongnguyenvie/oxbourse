//! `oxb_mod_marketdata`: the public books, their feeds and the index service (MKD-1..5, MKD-12,
//! MKD-13, MKD-20), the candles and public trades store (MKD-10) and the `candles`
//! operation (MKD-11). The writers [`MarketdataModule::writer`] returns fold index ticks and public
//! trades into UTC-aligned candles.
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `MarketdataModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

use std::sync::Arc;

use oxb_kernel_platform::{BackgroundTask, Deps, Module, ModuleRouter};
use oxb_mod_marketdata_port::DepthReader;

pub use crate::app::{IndexSample, TradeSample, Units, UnitsSource, UseCases};

use crate::app::Books;

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "marketdata";

/// The marketdata module, built once at boot by `oxb_app::modules::marketdata`.
pub struct MarketdataModule {
    cases: Arc<UseCases>,
    books: Arc<Books>,
}

impl MarketdataModule {
    /// Wires the use cases and the books on the shared components; the spot feed folds no
    /// candles until [`MarketdataModule::with_units`].
    pub fn new(deps: &Deps) -> Self {
        Self::build(deps, None)
    }

    /// As [`MarketdataModule::new`], with the units of a spot market the spot feed folds its
    /// fills with (MKD-30).
    pub fn with_units(deps: &Deps, units: Arc<dyn UnitsSource>) -> Self {
        Self::build(deps, Some(units))
    }

    fn build(deps: &Deps, units: Option<Arc<dyn UnitsSource>>) -> Self {
        let cases = Arc::new(UseCases::new(Arc::new(infra::PgStore), deps.db.clone()));
        let books = Arc::new(Books::new(deps, cases.clone(), units));
        Self { cases, books }
    }

    /// The depth of the books the feeds keep, for the modules that serve it (MKD-12).
    pub fn depth(&self) -> Arc<dyn DepthReader> {
        self.books.clone()
    }

    /// The use cases, whose `record_index_tick` and `record_trade` the index and spot feeds call.
    pub fn writer(&self) -> Arc<UseCases> {
        self.cases.clone()
    }
}

impl Module for MarketdataModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone(), self.books.clone())
    }

    /// One feed per shard and engine (MKD-13, MKD-20, FUT-20).
    fn background(&self) -> Vec<BackgroundTask> {
        self.books.feeds()
    }

    /// The same books for an `api` that runs no workers: rebuilt from the log, published by the
    /// workers' feeds (FUT-20, MKD-31).
    fn views(&self) -> Vec<BackgroundTask> {
        self.books.view_feeds()
    }
}

// The operations and their tags are checked in `crates/app/tests/module_router_tags.rs`
// (OXB-15.37, ENG-585).

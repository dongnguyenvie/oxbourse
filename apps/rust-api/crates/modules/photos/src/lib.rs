//! `oxb_mod_photos`: the member photo gallery: uploads through the files module, order, delete and
//! the first-photo reads other modules consume (PHO-1..12, ENG-342).
//!
//! Layout every module follows (RB-1 Design):
//! - [`domain`]: entities and rules, no IO.
//! - [`app`]: one use case per file on [`app::UseCases`].
//! - [`infra`]: the sqlx repository.
//! - [`http`]: one file per operation (handler, query / path / body DTOs), plus the router.
//!
//! `PhotosModule::new` only wires structs: no query, no dial (the offline build of
//! `oxb_bin_cli openapi` calls it).

pub mod app;
pub mod domain;
pub mod http;
pub mod infra;

pub use app::{Blocks, Consumers, Files, Members, PhotosProvider};

use std::sync::Arc;

use oxb_kernel_platform::{Deps, Module, ModuleRouter};

use crate::app::{Components, UseCases};

/// The module name: the tag of its operations and its job lane.
pub const NAME: &str = "photos";

/// The photos module, built once at boot by `oxb_app::modules::photos`.
pub struct PhotosModule {
    cases: Arc<UseCases>,
}

impl PhotosModule {
    /// Wires the use cases on the shared components and the providers it consumes.
    pub fn new(deps: &Deps, consumers: Consumers) -> Self {
        Self {
            cases: Arc::new(UseCases::new(Components {
                repo: Arc::new(infra::PgPhotos),
                db: deps.db.clone(),
                clock: deps.clock.clone(),
                storage: deps.storage.clone(),
                images: deps.images.clone(),
                guards: deps.guards.clone(),
                consumers,
                cdn_url: deps.config.storage.photo_cdn_url.clone(),
            })),
        }
    }

    /// The provider users (first photo, export), the console and moderation consume.
    pub fn provider(&self) -> Arc<PhotosProvider> {
        Arc::new(PhotosProvider::new(self.cases.clone()))
    }
}

impl Module for PhotosModule {
    fn name(&self) -> &'static str {
        NAME
    }

    fn router(&self) -> ModuleRouter {
        http::router(self.cases.clone())
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn router_operations() {
        let h = crate::app::testing::Harness::new();
        let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
            .nest("/v1", crate::http::router(h.cases.clone()))
            .split_for_parts();
        let v = serde_json::to_value(&doc).unwrap();
        let mut ops = Vec::new();
        for (path, item) in v["paths"].as_object().unwrap() {
            for (method, op) in item.as_object().unwrap() {
                assert_eq!(op["tags"], serde_json::json!(["photos"]), "{path}");
                ops.push((
                    method.clone(),
                    path.clone(),
                    op["operationId"].as_str().unwrap().to_owned(),
                ));
            }
        }
        ops.sort();
        let mut expected: Vec<(String, String, String)> = [
            ("get", "/v1/members/{memberId}/photos", "memberPhotos"),
            ("get", "/v1/photos", "myPhotos"),
            ("post", "/v1/photos", "confirmPhotoUpload"),
            ("delete", "/v1/photos/{id}", "deletePhoto"),
            ("put", "/v1/photos/order", "reorderPhotos"),
            ("post", "/v1/photos/uploads", "createPhotoUpload"),
        ]
        .into_iter()
        .map(|(m, p, o)| (m.to_owned(), p.to_owned(), o.to_owned()))
        .collect();
        expected.sort();
        assert_eq!(ops, expected);
    }
}

use app_core::Health;
use axum::{
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use rust_embed::RustEmbed;

/// The built UI (`ui/dist`), embedded at compile time; empty until `just build-ui`.
#[derive(RustEmbed)]
#[folder = "../../ui/dist/"]
#[allow_missing = true]
struct Assets;

pub fn router() -> Router {
    Router::new()
        .route("/api/health", get(health))
        .fallback(static_handler)
}

async fn health() -> Json<Health> {
    Json(Health::ok())
}

async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    if path.starts_with("api/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = if path.is_empty() { "index.html" } else { path };
    match Assets::get(path)
        .map(|f| (path, f))
        .or_else(|| Assets::get("index.html").map(|f| ("index.html", f)))
    {
        Some((p, file)) => {
            let mime = mime_guess::from_path(p).first_or_octet_stream();
            (
                [(header::CONTENT_TYPE, mime.as_ref().to_string())],
                file.data,
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "UI not built: run `just build-ui`").into_response(),
    }
}

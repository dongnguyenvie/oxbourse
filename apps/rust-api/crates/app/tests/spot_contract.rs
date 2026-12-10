//! OXB-15.32 (ENG-61, ENG-592): `cancelAllSpotOrders` lists the 404 it answers for a market with no
//! engine shard (`UNKNOWN_SYMBOL`), as `cancelAllFuturesOrders` does. Reads the offline OpenAPI
//! document: no database (building it needs a Tokio runtime only).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;

fn operation(doc: &Value, id: &str) -> Value {
    doc["paths"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|item| item.as_object().unwrap().values())
        .find(|op| op["operationId"] == id)
        .unwrap_or_else(|| panic!("no operation {id}"))
        .clone()
}

#[tokio::test]
async fn cancel_all_spot_orders_lists_unknown_symbol() {
    let doc = serde_json::to_value(oxb_app::document().unwrap()).unwrap();
    let op = operation(&doc, "cancelAllSpotOrders");
    let not_found = &op["responses"]["404"];
    assert!(not_found.is_object(), "cancelAllSpotOrders lists no 404");
    let text = not_found["description"].as_str().unwrap();
    assert!(
        text.contains("UNKNOWN_SYMBOL"),
        "404 does not name UNKNOWN_SYMBOL: {text}"
    );
}

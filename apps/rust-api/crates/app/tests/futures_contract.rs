//! OXB-15.24 (FUT-23, ENG-60, ENG-61, ENG-592): the futures operations of the contract list their
//! own refusals and answer named shapes. Reads the offline OpenAPI document: no database
//! (building it needs a Tokio runtime only).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;

fn contract() -> Value {
    serde_json::to_value(oxb_app::document().unwrap()).unwrap()
}

fn operation<'a>(doc: &'a Value, id: &str) -> &'a Value {
    doc["paths"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|item| item.as_object().unwrap().values())
        .find(|op| op["operationId"] == id)
        .unwrap_or_else(|| panic!("no operation {id}"))
}

/// A status and the codes its description names.
type Refusal = (&'static str, &'static [&'static str]);

/// Each operation, its 4xx / 5xx statuses and the codes their descriptions name.
const REFUSALS: &[(&str, &[Refusal])] = &[
    ("listFuturesMarkets", &[("503", &["ENGINE_UNAVAILABLE"])]),
    (
        "placeFuturesOrder",
        &[
            (
                "400",
                &[
                    "INVALID_TICK",
                    "INVALID_LOT",
                    "MIN_NOTIONAL",
                    "PRICE_BAND",
                    "REDUCE_ONLY_REJECTED",
                    "WOULD_IMMEDIATELY_TRIGGER",
                    "LEVERAGE_TOO_HIGH",
                    "INSUFFICIENT_MARGIN",
                ],
            ),
            ("401", &[]),
            ("404", &["UNKNOWN_SYMBOL"]),
            (
                "409",
                &[
                    "MARKET_HALTED",
                    "MARKET_REDUCE_ONLY",
                    "NO_MARK_PRICE",
                    "IDEMPOTENCY_CONFLICT",
                ],
            ),
            ("422", &[]),
            ("429", &[]),
            ("503", &["ENGINE_BUSY", "ENGINE_UNAVAILABLE"]),
        ],
    ),
    (
        "getFuturesOrder",
        &[("401", &[]), ("404", &["NOT_FOUND"]), ("422", &[])],
    ),
    (
        "cancelFuturesOrder",
        &[
            ("401", &[]),
            ("409", &["ORDER_NOT_OPEN"]),
            ("422", &[]),
            ("429", &[]),
            ("503", &["ENGINE_UNAVAILABLE"]),
        ],
    ),
    (
        "cancelAllFuturesOrders",
        &[
            ("401", &[]),
            ("404", &["UNKNOWN_SYMBOL"]),
            ("422", &[]),
            ("429", &[]),
            ("503", &["ENGINE_UNAVAILABLE"]),
        ],
    ),
    (
        "listFuturesOpenOrders",
        &[("400", &["INVALID_CURSOR"]), ("401", &[]), ("422", &[])],
    ),
    (
        "listFuturesOrderHistory",
        &[("400", &["INVALID_CURSOR"]), ("401", &[]), ("422", &[])],
    ),
    (
        "listFuturesMyTrades",
        &[("400", &["INVALID_CURSOR"]), ("401", &[]), ("422", &[])],
    ),
    (
        "listFuturesPositions",
        &[("401", &[]), ("422", &[]), ("503", &["ENGINE_UNAVAILABLE"])],
    ),
    (
        "setFuturesLeverage",
        &[
            ("400", &["LEVERAGE_TOO_HIGH", "INSUFFICIENT_MARGIN"]),
            ("401", &[]),
            ("404", &["UNKNOWN_SYMBOL"]),
            ("409", &["NO_MARK_PRICE", "IDEMPOTENCY_CONFLICT"]),
            ("422", &[]),
            ("503", &["ENGINE_UNAVAILABLE"]),
        ],
    ),
    (
        "adjustFuturesMargin",
        &[
            ("400", &["INSUFFICIENT_MARGIN"]),
            ("401", &[]),
            ("404", &["UNKNOWN_SYMBOL"]),
            (
                "409",
                &[
                    "NO_POSITION",
                    "MARGIN_TYPE_CROSS",
                    "NO_MARK_PRICE",
                    "IDEMPOTENCY_CONFLICT",
                ],
            ),
            ("422", &[]),
            ("503", &["ENGINE_UNAVAILABLE"]),
        ],
    ),
    (
        "getFuturesMarginType",
        &[("401", &[]), ("404", &["UNKNOWN_SYMBOL"]), ("422", &[])],
    ),
    (
        "setFuturesMarginType",
        &[
            ("401", &[]),
            ("404", &["UNKNOWN_SYMBOL"]),
            ("409", &["MARGIN_TYPE_LOCKED"]),
            ("422", &[]),
            ("503", &["ENGINE_UNAVAILABLE"]),
        ],
    ),
    ("getFuturesPositionMode", &[("401", &[])]),
    ("setFuturesPositionMode", &[("401", &[]), ("422", &[])]),
    (
        "listFuturesFundingRates",
        &[
            ("404", &["UNKNOWN_SYMBOL"]),
            ("422", &[]),
            ("503", &["ENGINE_UNAVAILABLE"]),
        ],
    ),
    (
        "getFuturesDepth",
        &[("404", &["UNKNOWN_SYMBOL"]), ("422", &[])],
    ),
];

#[tokio::test]
async fn every_futures_operation_lists_its_refusals() {
    let doc = contract();
    let mut wrong = Vec::new();
    for (id, expected) in REFUSALS {
        let responses = operation(&doc, id)["responses"].as_object().unwrap();
        let listed: Vec<&str> = responses
            .keys()
            .map(String::as_str)
            .filter(|s| s.starts_with('4') || s.starts_with('5'))
            .collect();
        let wanted: Vec<&str> = expected.iter().map(|(s, _)| *s).collect();
        if listed != wanted {
            wrong.push(format!("{id}: lists {listed:?}, expected {wanted:?}"));
            continue;
        }
        for (status, codes) in *expected {
            let response = &responses[*status];
            if response["content"]["application/problem+json"].is_null() {
                wrong.push(format!("{id} {status}: not a problem response"));
            }
            let description = response["description"].as_str().unwrap_or_default();
            for code in *codes {
                if !description.contains(code) {
                    wrong.push(format!("{id} {status}: does not name {code}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The 200 body of `id`: its component name and that component's properties, sorted.
fn answer(doc: &Value, id: &str) -> (String, Vec<String>) {
    let schema = &operation(doc, id)["responses"]["200"]["content"]["application/json"]["schema"];
    let name = schema["$ref"].as_str().unwrap().rsplit('/').next().unwrap();
    let mut fields: Vec<String> = doc["components"]["schemas"][name]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    fields.sort();
    (name.to_owned(), fields)
}

#[tokio::test]
async fn futures_answers_are_wrapped_and_named() {
    let doc = contract();
    let expected: &[(&str, &str, &[&str])] = &[
        ("placeFuturesOrder", "FuturesOrderResponse", &["order"]),
        ("getFuturesOrder", "FuturesOrderResponse", &["order"]),
        ("cancelFuturesOrder", "FuturesOrderResponse", &["order"]),
        (
            "setFuturesLeverage",
            "FuturesPositionResponse",
            &["position"],
        ),
        (
            "adjustFuturesMargin",
            "FuturesPositionResponse",
            &["position"],
        ),
        (
            "setFuturesMarginType",
            "FuturesPositionResponse",
            &["position"],
        ),
        ("getFuturesDepth", "GetFuturesDepthResponse", &["depth"]),
        (
            "listFuturesMarkets",
            "ListFuturesMarketsResponse",
            &["markets"],
        ),
        (
            "listFuturesPositions",
            "ListFuturesPositionsResponse",
            &["positions"],
        ),
        (
            "listFuturesFundingRates",
            "ListFuturesFundingRatesResponse",
            &["nextFundingTime", "rates", "symbol"],
        ),
        (
            "adminFuturesFundingRates",
            "ListFuturesFundingRatesResponse",
            &["nextFundingTime", "rates", "symbol"],
        ),
        (
            "getFuturesPositionMode",
            "FuturesPositionModeResponse",
            &["dualSidePosition"],
        ),
        (
            "setFuturesPositionMode",
            "FuturesPositionModeResponse",
            &["dualSidePosition"],
        ),
    ];
    let mut wrong = Vec::new();
    for (id, name, fields) in expected {
        let got = answer(&doc, id);
        if got.0 != *name || got.1 != *fields {
            wrong.push(format!("{id}: {got:?}, expected ({name}, {fields:?})"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

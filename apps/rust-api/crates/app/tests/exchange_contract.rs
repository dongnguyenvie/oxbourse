//! OXB-15.25 (ENG-58, ENG-60, ENG-64, ENG-592, SEC-9, FCT-10, BIN-21): the wallet, faucet,
//! binary, paper and spot order operations of the contract list their own refusals, the exchange
//! lists are `listFoo` / `adminListFoo`, and the answers are named `FooBarResponse`. Reads the
//! offline OpenAPI document: no database (building it needs a Tokio runtime only).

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
    (
        "createWithdrawal",
        &[
            ("400", &["INVALID_ADDRESS", "INVALID_AMOUNT"]),
            ("401", &[]),
            ("403", &["WITHDRAWALS_DISABLED_DEMO", "STEP_UP_REQUIRED"]),
            ("404", &["NOT_FOUND"]),
            ("409", &["IDEMPOTENCY_CONFLICT"]),
            (
                "422",
                &[
                    "WITHDRAW_LIMIT_EXCEEDED",
                    "INSUFFICIENT_FUNDS",
                    "ADDRESS_NOT_WHITELISTED",
                ],
            ),
        ],
    ),
    (
        "addWithdrawAddress",
        &[
            ("400", &["INVALID_ADDRESS"]),
            ("401", &[]),
            ("403", &["STEP_UP_REQUIRED"]),
            ("404", &[]),
            ("409", &["ADDRESS_EXISTS"]),
            ("422", &["WHITELIST_FULL"]),
        ],
    ),
    (
        "setWithdrawWhitelist",
        &[("401", &[]), ("403", &["STEP_UP_REQUIRED"]), ("422", &[])],
    ),
    (
        "removeWithdrawAddress",
        &[
            ("401", &[]),
            ("403", &["STEP_UP_REQUIRED"]),
            ("404", &[]),
            ("422", &[]),
        ],
    ),
    (
        "depositAddress",
        &[
            ("401", &[]),
            ("404", &[]),
            ("422", &["DEPOSIT_DISABLED"]),
            ("503", &["DEPOSIT_UNAVAILABLE"]),
        ],
    ),
    (
        "adminApproveWithdrawal",
        &[
            ("401", &[]),
            ("403", &[]),
            ("404", &[]),
            (
                "409",
                &["WITHDRAWAL_NOT_PENDING", "SECOND_APPROVER_REQUIRED"],
            ),
            ("422", &[]),
        ],
    ),
    (
        "adminRejectWithdrawal",
        &[
            ("400", &["REASON_REQUIRED"]),
            ("401", &[]),
            ("403", &[]),
            ("404", &[]),
            ("409", &["WITHDRAWAL_NOT_PENDING"]),
            ("422", &[]),
        ],
    ),
    (
        "adminReplaceWithdrawal",
        &[
            ("401", &[]),
            ("403", &[]),
            ("404", &[]),
            ("409", &["WITHDRAWAL_NOT_PENDING"]),
            ("422", &[]),
        ],
    ),
    (
        "adminFailWithdrawal",
        &[
            ("400", &["REASON_REQUIRED"]),
            ("401", &[]),
            ("403", &[]),
            ("404", &[]),
            ("409", &["WITHDRAWAL_NOT_PENDING"]),
            ("422", &[]),
        ],
    ),
    (
        "createFaucetTopup",
        &[
            ("401", &[]),
            ("403", &["FAUCET_DISABLED", "FAUCET_PAUSED"]),
            ("409", &["IDEMPOTENCY_CONFLICT"]),
            (
                "422",
                &["FAUCET_ASSET_UNAVAILABLE", "FAUCET_LIMIT_EXCEEDED"],
            ),
            ("429", &[]),
        ],
    ),
    (
        "adminGrantFaucet",
        &[
            ("401", &[]),
            ("403", &["PERMISSION_REQUIRED", "FAUCET_DISABLED"]),
            ("404", &[]),
            ("409", &["IDEMPOTENCY_CONFLICT"]),
            (
                "422",
                &["FAUCET_ASSET_UNAVAILABLE", "FAUCET_LIMIT_EXCEEDED"],
            ),
        ],
    ),
    (
        "placeBinaryOrder",
        &[
            ("401", &[]),
            ("403", &[]),
            ("404", &[]),
            ("409", &["ROUND_NOT_OPEN", "IDEMPOTENCY_CONFLICT"]),
            (
                "422",
                &[
                    "STAKE_OUT_OF_LIMITS",
                    "BINARY_EXPOSURE_LIMIT",
                    "INSUFFICIENT_FUNDS",
                ],
            ),
            ("429", &[]),
        ],
    ),
    (
        "claimPaperFunds",
        &[("401", &[]), ("429", &["RATE_LIMITED"])],
    ),
    (
        "resetPaperAccount",
        &[("401", &[]), ("409", &["OPERATION_IN_PROGRESS"])],
    ),
    (
        "placeSpotOrder",
        &[
            (
                "400",
                &["INVALID_TICK", "INVALID_LOT", "MIN_NOTIONAL", "PRICE_BAND"],
            ),
            ("401", &[]),
            ("403", &[]),
            ("404", &["UNKNOWN_SYMBOL"]),
            ("409", &["MARKET_HALTED", "IDEMPOTENCY_CONFLICT"]),
            ("422", &["INSUFFICIENT_FUNDS"]),
            ("429", &[]),
            ("503", &["ENGINE_BUSY", "ENGINE_UNAVAILABLE"]),
        ],
    ),
    (
        "cancelSpotOrder",
        &[
            ("400", &[]),
            ("401", &[]),
            ("403", &[]),
            ("404", &[]),
            ("409", &["ORDER_NOT_OPEN"]),
            ("422", &[]),
            ("429", &[]),
            ("503", &["ENGINE_UNAVAILABLE"]),
        ],
    ),
];

#[tokio::test]
async fn exchange_operations_list_their_refusals() {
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

/// The 2xx body of `id`: its component name and that component's properties, sorted.
fn answer(doc: &Value, id: &str) -> (String, Vec<String>) {
    let responses = &operation(doc, id)["responses"];
    let success = if responses["200"].is_null() {
        &responses["201"]
    } else {
        &responses["200"]
    };
    let schema = &success["content"]["application/json"]["schema"];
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
async fn exchange_answers_are_named() {
    let doc = contract();
    let expected: &[(&str, &str, &[&str])] = &[
        (
            "createFaucetTopup",
            "CreateFaucetTopupResponse",
            &["grant", "replayed"],
        ),
        (
            "adminGrantFaucet",
            "AdminGrantFaucetResponse",
            &["grant", "replayed"],
        ),
        (
            "adminGetFaucetStats",
            "AdminGetFaucetStatsResponse",
            &["stats"],
        ),
        (
            "adminSetFaucetPaused",
            "AdminSetFaucetPausedResponse",
            &["stats"],
        ),
        ("adminGetMmBot", "MmBotResponse", &["mmBot"]),
        ("adminStartMmBot", "MmBotResponse", &["mmBot"]),
        ("adminStopMmBot", "MmBotResponse", &["mmBot"]),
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

#[tokio::test]
async fn exchange_lists_are_named_list() {
    let doc = contract();
    for (path, id) in [
        ("/v1/binary/orders", "listMyBinaryOrders"),
        ("/v1/binary/rounds", "listBinaryRounds"),
        ("/v1/wallet/withdrawals", "listMyWithdrawals"),
        ("/v1/wallet/withdraw-addresses", "listWithdrawAddresses"),
        ("/v1/admin/binary/rounds", "adminListBinaryRounds"),
        ("/v1/admin/wallet/withdrawals", "adminListWithdrawals"),
        (
            "/v1/admin/copytrading/lead-applications",
            "adminListLeadApplications",
        ),
        ("/v1/admin/futures/positions", "adminListFuturesPositions"),
    ] {
        assert_eq!(doc["paths"][path]["get"]["operationId"], id, "{path}");
    }
}

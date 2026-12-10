//! OXB-15.23 (CPY-77, ENG-58, ENG-60, ENG-61, ENG-62, ENG-592): the copytrading operations of the
//! contract have camelCase ids and plural paths, list their own refusals and answer named shapes.
//! Reads the offline OpenAPI document: no database (building it needs a Tokio runtime only).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;

fn contract() -> Value {
    serde_json::to_value(oxb_app::document().unwrap()).unwrap()
}

/// `(path, operation)` of every copytrading operation, member and staff.
fn copytrading(doc: &Value) -> Vec<(&str, &Value)> {
    doc["paths"]
        .as_object()
        .unwrap()
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .unwrap()
                .values()
                .map(move |op| (path.as_str(), op))
        })
        .filter(|(_, op)| {
            matches!(
                op["tags"][0].as_str(),
                Some("copytrading" | "admin-copytrading")
            )
        })
        .collect()
}

/// A status and the codes its description names.
type Refusal = (&'static str, &'static [&'static str]);

const AUTH: Refusal = ("401", &[]);
const STAFF: Refusal = ("403", &["PERMISSION_REQUIRED"]);
const INVALID: Refusal = ("422", &["VALIDATION_FAILED"]);
const CURSOR: Refusal = ("400", &["INVALID_CURSOR"]);
const MISSING: Refusal = ("404", &["NOT_FOUND"]);
const LIMITED: Refusal = ("429", &[]);
const NO_LOG: Refusal = ("503", &["ENGINE_UNAVAILABLE"]);
const ENGINE: Refusal = ("503", &["ENGINE_BUSY", "ENGINE_UNAVAILABLE"]);
const FILTERS: Refusal = (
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
);

/// Each operation with its 4xx / 5xx statuses, in order.
const REFUSALS: &[(&str, &[Refusal])] = &[
    (
        "applyLeadTrader",
        &[
            AUTH,
            ("403", &["LEAD_NOT_ELIGIBLE"]),
            (
                "409",
                &[
                    "LEAD_ALREADY",
                    "LEAD_APPLICATION_PENDING",
                    "LEAD_NICKNAME_TAKEN",
                ],
            ),
            INVALID,
        ],
    ),
    ("getMyLeadApplication", &[AUTH, MISSING]),
    ("getMyLeadPortfolio", &[AUTH, MISSING]),
    (
        "updateMyLeadPortfolio",
        &[AUTH, MISSING, ("409", &["LEAD_NICKNAME_TAKEN"]), INVALID],
    ),
    (
        "followLeadTrader",
        &[
            AUTH,
            ("403", &["COPY_OWN_PORTFOLIO", "COPY_INVITE_REQUIRED"]),
            MISSING,
            (
                "409",
                &[
                    "COPY_PORTFOLIO_SUSPENDED",
                    "COPY_ALREADY_FOLLOWING",
                    "COPY_FOLLOW_LIMIT",
                    "COPY_PORTFOLIO_FULL",
                ],
            ),
            (
                "422",
                &[
                    "VALIDATION_FAILED",
                    "COPY_AMOUNT_TOO_LOW",
                    "INSUFFICIENT_FUNDS",
                ],
            ),
            NO_LOG,
        ],
    ),
    ("listMyCopyWallets", &[CURSOR, AUTH, INVALID, NO_LOG]),
    ("getMyCopyWallet", &[AUTH, MISSING, INVALID, NO_LOG]),
    ("unfollowLeadTrader", &[AUTH, MISSING, INVALID, NO_LOG]),
    (
        "updateMyCopyWallet",
        &[
            AUTH,
            MISSING,
            ("409", &["COPY_NOT_ACTIVE"]),
            INVALID,
            NO_LOG,
        ],
    ),
    (
        "transferMyLeadPortfolioFunds",
        &[
            AUTH,
            MISSING,
            ("409", &["IDEMPOTENCY_CONFLICT"]),
            (
                "422",
                &[
                    "VALIDATION_FAILED",
                    "INSUFFICIENT_FUNDS",
                    "COPY_WITHDRAW_LIMIT",
                ],
            ),
            NO_LOG,
        ],
    ),
    (
        "listMyLeadPortfolioTransfers",
        &[CURSOR, AUTH, MISSING, INVALID],
    ),
    ("getMyLeadPortfolioBalance", &[AUTH, MISSING, NO_LOG]),
    (
        "placeMyLeadPortfolioOrder",
        &[
            FILTERS,
            AUTH,
            ("404", &["NOT_FOUND", "UNKNOWN_SYMBOL"]),
            (
                "409",
                &[
                    "COPY_PORTFOLIO_SUSPENDED",
                    "MARKET_HALTED",
                    "MARKET_REDUCE_ONLY",
                    "NO_MARK_PRICE",
                    "IDEMPOTENCY_CONFLICT",
                ],
            ),
            INVALID,
            LIMITED,
            ENGINE,
        ],
    ),
    (
        "cancelMyLeadPortfolioOrder",
        &[
            AUTH,
            MISSING,
            ("409", &["ORDER_NOT_OPEN"]),
            INVALID,
            LIMITED,
            NO_LOG,
        ],
    ),
    (
        "cancelAllMyLeadPortfolioOrders",
        &[
            AUTH,
            ("404", &["NOT_FOUND", "UNKNOWN_SYMBOL"]),
            INVALID,
            LIMITED,
            NO_LOG,
        ],
    ),
    (
        "closeMyLeadPortfolioPosition",
        &[
            FILTERS,
            AUTH,
            ("404", &["NOT_FOUND", "UNKNOWN_SYMBOL"]),
            (
                "409",
                &[
                    "MARKET_HALTED",
                    "MARKET_REDUCE_ONLY",
                    "NO_MARK_PRICE",
                    "IDEMPOTENCY_CONFLICT",
                ],
            ),
            INVALID,
            LIMITED,
            ENGINE,
        ],
    ),
    (
        "setMyLeadPortfolioLeverage",
        &[
            ("400", &["LEVERAGE_TOO_HIGH", "INSUFFICIENT_MARGIN"]),
            AUTH,
            ("404", &["NOT_FOUND", "UNKNOWN_SYMBOL"]),
            ("409", &["NO_MARK_PRICE", "IDEMPOTENCY_CONFLICT"]),
            INVALID,
            NO_LOG,
        ],
    ),
    (
        "listMyLeadPortfolioPositions",
        &[AUTH, MISSING, INVALID, NO_LOG],
    ),
    (
        "listMyLeadPortfolioOpenOrders",
        &[CURSOR, AUTH, MISSING, INVALID],
    ),
    (
        "listMyLeadPortfolioOrderHistory",
        &[CURSOR, AUTH, MISSING, INVALID],
    ),
    ("listLeaderboard", &[CURSOR, AUTH, INVALID]),
    ("getLeadTrader", &[AUTH, MISSING, INVALID]),
    ("listMyCopyMirrors", &[CURSOR, AUTH, INVALID]),
    ("listMyCopyProfitShares", &[CURSOR, AUTH, INVALID]),
    ("adminListLeadApplications", &[CURSOR, AUTH, STAFF, INVALID]),
    (
        "adminApproveLeadApplication",
        &[
            AUTH,
            STAFF,
            MISSING,
            (
                "409",
                &[
                    "LEAD_APPLICATION_DECIDED",
                    "LEAD_ALREADY",
                    "LEAD_NICKNAME_TAKEN",
                ],
            ),
            INVALID,
        ],
    ),
    (
        "adminRejectLeadApplication",
        &[
            AUTH,
            STAFF,
            MISSING,
            ("409", &["LEAD_APPLICATION_DECIDED"]),
            INVALID,
        ],
    ),
    ("adminLeadPortfolios", &[CURSOR, AUTH, STAFF, INVALID]),
    (
        "adminSuspendLeadPortfolio",
        &[AUTH, STAFF, MISSING, INVALID],
    ),
    (
        "adminRestoreLeadPortfolio",
        &[AUTH, STAFF, MISSING, INVALID],
    ),
    (
        "adminSetLeadPortfolioHidden",
        &[AUTH, STAFF, MISSING, INVALID],
    ),
    (
        "adminSetLeadPortfolioCaps",
        &[AUTH, STAFF, MISSING, INVALID],
    ),
];

#[tokio::test]
async fn copytrading_ids_are_camel_case_and_paths_plural() {
    let doc = contract();
    let ops = copytrading(&doc);
    let mut ids: Vec<&str> = ops
        .iter()
        .map(|(_, op)| op["operationId"].as_str().unwrap())
        .collect();
    ids.sort_unstable();
    let mut wanted: Vec<&str> = REFUSALS.iter().map(|(id, _)| *id).collect();
    wanted.sort_unstable();
    assert_eq!(ids, wanted);
    let singular: Vec<&str> = ops
        .iter()
        .map(|(path, _)| *path)
        .filter(|p| p.split('/').any(|segment| segment == "lead-portfolio"))
        .collect();
    assert!(singular.is_empty(), "singular paths: {singular:?}");
}

#[tokio::test]
async fn every_copytrading_operation_lists_its_refusals() {
    let doc = contract();
    let ops = copytrading(&doc);
    let mut wrong = Vec::new();
    for (id, expected) in REFUSALS {
        let Some((_, op)) = ops.iter().find(|(_, op)| op["operationId"] == *id) else {
            wrong.push(format!("{id}: no such operation"));
            continue;
        };
        let responses = op["responses"].as_object().unwrap();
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

/// The success body of `id`: its component name and that component's properties, sorted.
fn answer(doc: &Value, id: &str) -> Option<(String, Vec<String>)> {
    let ops = copytrading(doc);
    let (_, op) = ops.iter().find(|(_, op)| op["operationId"] == id)?;
    let ok = &op["responses"];
    let ok = if ok["201"].is_null() {
        &ok["200"]
    } else {
        &ok["201"]
    };
    let name = ok["content"]["application/json"]["schema"]["$ref"]
        .as_str()?
        .rsplit('/')
        .next()?;
    let mut fields: Vec<String> = doc["components"]["schemas"][name]["properties"]
        .as_object()?
        .keys()
        .cloned()
        .collect();
    fields.sort();
    Some((name.to_owned(), fields))
}

#[tokio::test]
async fn copytrading_answers_are_wrapped_and_named() {
    let doc = contract();
    let expected: &[(&str, &str, &str)] = &[
        ("applyLeadTrader", "LeadApplicationResponse", "application"),
        (
            "getMyLeadApplication",
            "LeadApplicationResponse",
            "application",
        ),
        ("getMyLeadPortfolio", "LeadPortfolioResponse", "portfolio"),
        (
            "updateMyLeadPortfolio",
            "LeadPortfolioResponse",
            "portfolio",
        ),
        ("followLeadTrader", "CopyWalletResponse", "wallet"),
        ("getMyCopyWallet", "CopyWalletResponse", "wallet"),
        ("unfollowLeadTrader", "CopyWalletResponse", "wallet"),
        ("updateMyCopyWallet", "CopyWalletResponse", "wallet"),
        ("getLeadTrader", "LeadTraderResponse", "leadTrader"),
        (
            "getMyLeadPortfolioBalance",
            "LeadPortfolioBalanceResponse",
            "balance",
        ),
        (
            "transferMyLeadPortfolioFunds",
            "LeadPortfolioTransferResponse",
            "transfer",
        ),
        (
            "placeMyLeadPortfolioOrder",
            "LeadPortfolioOrderResponse",
            "order",
        ),
        (
            "cancelMyLeadPortfolioOrder",
            "LeadPortfolioOrderResponse",
            "order",
        ),
        (
            "closeMyLeadPortfolioPosition",
            "LeadPortfolioOrderResponse",
            "order",
        ),
        (
            "cancelAllMyLeadPortfolioOrders",
            "CancelAllMyLeadPortfolioOrdersResponse",
            "canceledOrderIds",
        ),
        (
            "setMyLeadPortfolioLeverage",
            "LeadPortfolioPositionResponse",
            "position",
        ),
        (
            "listMyLeadPortfolioPositions",
            "ListMyLeadPortfolioPositionsResponse",
            "positions",
        ),
        (
            "adminApproveLeadApplication",
            "AdminLeadPortfolioResponse",
            "portfolio",
        ),
        (
            "adminRejectLeadApplication",
            "AdminLeadApplicationResponse",
            "application",
        ),
        (
            "adminSuspendLeadPortfolio",
            "AdminLeadPortfolioResponse",
            "portfolio",
        ),
        (
            "adminRestoreLeadPortfolio",
            "AdminLeadPortfolioResponse",
            "portfolio",
        ),
        (
            "adminSetLeadPortfolioHidden",
            "AdminLeadPortfolioResponse",
            "portfolio",
        ),
        (
            "adminSetLeadPortfolioCaps",
            "AdminLeadPortfolioResponse",
            "portfolio",
        ),
    ];
    let mut wrong = Vec::new();
    for (id, name, field) in expected {
        let got = answer(&doc, id);
        if got != Some(((*name).to_owned(), vec![(*field).to_owned()])) {
            wrong.push(format!("{id}: {got:?}, expected ({name}, [{field}])"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

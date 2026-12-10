//! OXB-15.12: every refused staff call leaves a `permission_denied` audit row (ADM-6, ENG-71), on
//! Postgres (`TEST_DATABASE_URL`, skipped when unset), through the real router.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;

use admin_common::app;
use serde_json::{Value, json};

#[tokio::test]
async fn a_refused_staff_call_is_audited_in_every_module() {
    let Some(a) = app().await else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
        return;
    };
    // A moderator has no `exchange:*` permission and no `revenue:read`.
    let moderator = a.staff("moderator").await;
    let id = "0192a000-0000-7000-8000-0000000000ff";
    let approve = format!("/v1/admin/wallet/withdrawals/{id}/approve");
    let reject = format!("/v1/admin/wallet/withdrawals/{id}/reject");
    let calls: [(&str, &str, Option<Value>, &str); 7] = [
        (
            "GET",
            "/v1/admin/wallet/withdrawals",
            None,
            "adminListWithdrawals",
        ),
        ("POST", &approve, None, "adminApproveWithdrawal"),
        (
            "POST",
            &reject,
            Some(json!({ "reason": "no" })),
            "adminRejectWithdrawal",
        ),
        ("GET", "/v1/admin/faucet/stats", None, "adminGetFaucetStats"),
        (
            "PUT",
            "/v1/admin/faucet/paused",
            Some(json!({ "paused": true })),
            "adminSetFaucetPaused",
        ),
        (
            "GET",
            "/v1/admin/metrics?from=2026-01-01&to=2026-01-03&metrics=REVENUE",
            None,
            "adminMetrics.revenue",
        ),
        (
            "GET",
            "/v1/admin/copytrading/lead-applications",
            None,
            "adminListLeadApplications",
        ),
    ];
    for (method, path, body, operation) in calls {
        let r = a.call(method, path, Some(&moderator.token), body).await;
        assert_eq!(
            (r.status, r.code()),
            (403, "PERMISSION_REQUIRED"),
            "{operation} {:?}",
            r.body
        );
        let rows: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM admin_audit_events WHERE actor_id = $1::uuid \
             AND action = 'permission_denied' AND after_state->>'operation' = $2",
        )
        .bind(&moderator.id)
        .bind(operation)
        .fetch_one(a.pool())
        .await
        .unwrap();
        assert_eq!(rows, 1, "no permission_denied row for {operation}");
    }
}

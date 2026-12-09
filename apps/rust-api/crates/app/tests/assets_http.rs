//! HTTP tests of the asset registry (OXB-3.2, WAL-7, WAL-8): the public reads and the staff writes
//! behind `exchange:assets_write`, their audit rows and the `assets.changed` outbox event of each
//! write (rolled back with a refused write), and the cache dropped on a change.
//! Needs a Postgres migrated by `oxb_bin_cli migrate` (`TEST_DATABASE_URL`), skipped when unset.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use admin_common::*;
use serde_json::json;

macro_rules! app {
    () => {
        match app().await {
            Some(a) => a,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
                return;
            }
        }
    };
}

/// A fresh `^[A-Z0-9]{2,12}$` code.
fn code() -> String {
    let mut n = oxb_kernel_core::ids::new().as_u128();
    let mut s = String::from("Q");
    for _ in 0..9 {
        let d = (n % 36) as u8;
        s.push(char::from(if d < 10 { b'0' + d } else { b'A' + d - 10 }));
        n /= 36;
    }
    s
}

/// `assets.changed` rows naming `id`, or `network` too (a network write names the network).
async fn changed(a: &App, id: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM outbox_events WHERE topic = 'assets.changed' AND (payload->>'id' = $1 \
         OR payload->>'id' IN (SELECT id::text FROM asset_networks WHERE asset_id::text = $1))",
    )
    .bind(id)
    .fetch_one(a.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn registry_reads_and_staff_writes() {
    let a = app!();
    let (admin, moderator) = (a.staff("admin").await, a.staff("moderator").await);

    // seeded registry (WAL-6, WAL-7): public reads of enabled assets
    let r = a.call("GET", "/v1/assets/ETH", None, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["asset"]["code"], "ETH");
    assert!(
        r.body["asset"]["networks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n["kind"] == "native")
    );
    let r = a.call("GET", "/v1/assets/NOPE99", None, None).await;
    assert_eq!((r.status, r.code()), (404, "NOT_FOUND"));

    // RBAC: moderator has no exchange:assets_write; no token is 401
    let c = code();
    let create = json!({"code": c, "name": "Test coin", "scale": 8});
    let r = a
        .call(
            "POST",
            "/v1/admin/assets",
            Some(&moderator.token),
            body(create.clone()),
        )
        .await;
    assert_eq!(r.status, 403, "{:?}", r.body);
    let r = a
        .call("GET", "/v1/admin/assets", Some(&moderator.token), None)
        .await;
    assert_eq!(r.status, 403);
    let r = a.call("GET", "/v1/admin/assets", None, None).await;
    assert_eq!(r.status, 401);

    // create: enabled, no networks, 201, one assets.changed
    let r = a
        .call(
            "POST",
            "/v1/admin/assets",
            Some(&admin.token),
            body(create.clone()),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let asset = r.body["asset"].clone();
    assert_eq!(
        (asset["enabled"].as_bool(), asset["scale"].as_i64()),
        (Some(true), Some(8))
    );
    assert!(asset["networks"].as_array().unwrap().is_empty());
    let id = asset["id"].as_str().unwrap().to_owned();
    assert_eq!(changed(&a, &id).await, 1);
    let r = a.call("GET", &format!("/v1/assets/{c}"), None, None).await;
    assert_eq!(
        r.status, 200,
        "the cache is dropped on a change: {:?}",
        r.body
    );

    // refusals: duplicate code, bad code, scale out of range
    for bad in [
        create.clone(),
        json!({"code": "a", "name": "x", "scale": 2}),
        json!({"code": code(), "name": "x", "scale": 37}),
    ] {
        let r = a
            .call(
                "POST",
                "/v1/admin/assets",
                Some(&admin.token),
                body(bad.clone()),
            )
            .await;
        assert_eq!(
            (r.status, r.code()),
            (422, "VALIDATION_FAILED"),
            "{bad}: {:?}",
            r.body
        );
    }

    // networks: created with deposits and withdrawals off
    let network = json!({
        "chainId": 11155111, "kind": "native", "decimals": 18,
        "minDeposit": "1000", "minWithdraw": "2000", "maxWithdraw": "900000",
        "withdrawFee": "10", "confirmations": 12
    });
    let path = format!("/v1/admin/assets/{id}/networks");
    let r = a
        .call("POST", &path, Some(&admin.token), body(network.clone()))
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let n = r.body["asset"]["networks"][0].clone();
    assert_eq!(
        (
            n["depositEnabled"].as_bool(),
            n["withdrawEnabled"].as_bool()
        ),
        (Some(false), Some(false))
    );
    let nid = n["id"].as_str().unwrap().to_owned();
    assert_eq!(changed(&a, &id).await, 2);
    // the asset already on that chain: 422, and the refused write published nothing
    let r = a
        .call("POST", &path, Some(&admin.token), body(network.clone()))
        .await;
    assert_eq!(
        (r.status, r.code()),
        (422, "VALIDATION_FAILED"),
        "{:?}",
        r.body
    );
    assert_eq!(
        changed(&a, &id).await,
        2,
        "assets.changed rolls back with the write"
    );
    // maxWithdraw below minWithdraw; an erc20 without its contract; unknown asset
    let mut low = network.clone();
    low["chainId"] = json!(1);
    low["maxWithdraw"] = json!("1");
    let r = a.call("POST", &path, Some(&admin.token), body(low)).await;
    assert_eq!(r.status, 422, "{:?}", r.body);
    let erc = json!({
        "chainId": 5, "kind": "erc20", "decimals": 6, "minDeposit": "0", "minWithdraw": "0",
        "withdrawFee": "0", "confirmations": 1
    });
    let r = a.call("POST", &path, Some(&admin.token), body(erc)).await;
    assert_eq!(r.status, 422, "{:?}", r.body);
    let unknown = oxb_kernel_core::ids::new_string();
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/assets/{unknown}/networks"),
            Some(&admin.token),
            body(network.clone()),
        )
        .await;
    assert_eq!((r.status, r.code()), (404, "NOT_FOUND"));

    // update a network: enable deposits, remove the withdraw cap (null)
    let npath = format!("/v1/admin/assets/{id}/networks/{nid}");
    let r = a
        .call(
            "PATCH",
            &npath,
            Some(&admin.token),
            body(json!({"depositEnabled": true, "maxWithdraw": null, "confirmations": 6})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let n = r.body["asset"]["networks"][0].clone();
    assert_eq!(
        (n["depositEnabled"].as_bool(), n["confirmations"].as_i64()),
        (Some(true), Some(6))
    );
    assert!(n["maxWithdraw"].is_null(), "{n:?}");
    assert_eq!(changed(&a, &id).await, 3);
    let r = a
        .call(
            "PATCH",
            &format!("/v1/admin/assets/{id}/networks/{unknown}"),
            Some(&admin.token),
            body(json!({"depositEnabled": true})),
        )
        .await;
    assert_eq!((r.status, r.code()), (404, "NOT_FOUND"));

    // disable the asset: hidden from the public reads, still in the staff list
    let r = a
        .call(
            "PATCH",
            &format!("/v1/admin/assets/{id}"),
            Some(&admin.token),
            body(json!({"enabled": false, "name": "Renamed"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        (
            r.body["asset"]["enabled"].as_bool(),
            r.body["asset"]["name"].as_str()
        ),
        (Some(false), Some("Renamed"))
    );
    assert_eq!(changed(&a, &id).await, 4);
    let r = a.call("GET", &format!("/v1/assets/{c}"), None, None).await;
    assert_eq!(
        (r.status, r.code()),
        (404, "NOT_FOUND"),
        "a disabled asset is NOT_FOUND"
    );
    let r = a.call("GET", "/v1/assets", None, None).await;
    assert_eq!(r.status, 200);
    assert!(
        !r.body["assets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == id.as_str())
    );
    let r = a
        .call("GET", "/v1/admin/assets", Some(&admin.token), None)
        .await;
    assert_eq!(r.status, 200);
    assert!(
        r.body["assets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == id.as_str() && x["enabled"] == false)
    );
    let r = a
        .call(
            "PATCH",
            &format!("/v1/admin/assets/{unknown}"),
            Some(&admin.token),
            body(json!({"enabled": true})),
        )
        .await;
    assert_eq!((r.status, r.code()), (404, "NOT_FOUND"));

    // audit rows of the four writes
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/audit-log?first=50&actorId={}", admin.id),
            Some(&admin.token),
            None,
        )
        .await;
    let actions = audit_actions(&r.body);
    for want in [
        "asset.create",
        "asset.update",
        "asset_network.create",
        "asset_network.update",
    ] {
        assert!(actions.iter().any(|x| x == want), "{want}: {actions:?}");
    }
}

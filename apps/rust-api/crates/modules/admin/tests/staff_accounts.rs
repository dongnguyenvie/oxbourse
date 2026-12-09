//! The staff-account repository on `TEST_DATABASE_URL`; skipped when it is not set (ENG-440).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::Utc;
use oxb_kernel_core::ids;
use oxb_mod_admin::app::StaffRepository;
use oxb_mod_admin::domain::Account;
use oxb_mod_admin::infra::PgStore;

fn account(email: &str, role: &str) -> Account {
    let now = Utc::now();
    Account {
        id: ids::new_string(),
        email: email.into(),
        password_hash: "hash".into(),
        must_change_password: true,
        role: role.into(),
        status: "ACTIVE".into(),
        totp_secret_enc: None,
        totp_pending_enc: None,
        totp_enabled_at: None,
        failed_attempts: 0,
        failed_window_start: None,
        locked_until: None,
        last_sign_in_at: None,
        created_at: now,
        updated_at: now,
    }
}

async fn live_sessions(db: &oxb_kernel_db::Db, admin: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM admin_sessions WHERE admin_id = $1::uuid AND revoked_at IS NULL",
    )
    .bind(admin)
    .fetch_one(db.pool())
    .await
    .unwrap()
}

#[tokio::test]
async fn staff_accounts_repo() {
    let Some(db) = oxb_kernel_testkit::db() else {
        return;
    };
    let repo = PgStore;
    let now = Utc::now();
    let creator =
        oxb_kernel_testkit::seed_staff(&db, &oxb_kernel_testkit::email("c"), "admin", "x", None)
            .await;

    // create + list + duplicate email.
    let email = oxb_kernel_testkit::email("staff");
    let acc = account(&email, "moderator");
    repo.create_account(db.conn(), &acc, &creator)
        .await
        .unwrap();
    let listed = repo.list_accounts(db.conn()).await.unwrap();
    let got = listed.iter().find(|a| a.id == acc.id).unwrap();
    assert_eq!(
        (got.email.as_str(), got.role.as_str()),
        (email.as_str(), "moderator")
    );
    assert!(got.must_change_password);
    let dup = account(&email, "admin");
    let err = repo
        .create_account(db.conn(), &dup, &creator)
        .await
        .unwrap_err();
    assert_eq!(err.constraint(), Some("admin_accounts_email_key"));

    // set_role returns the updated account; unknown / malformed ids find nothing.
    let updated = repo
        .set_role(db.conn(), &acc.id, "admin", now)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(updated.role, "admin");
    assert!(
        repo.set_role(db.conn(), &ids::new_string(), "admin", now)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        repo.set_role(db.conn(), "nope", "admin", now)
            .await
            .unwrap()
            .is_none()
    );

    // disable revokes the sessions (one transaction), enable clears the lock.
    oxb_kernel_testkit::seed_staff_session(&db, &acc.id, &ids::new_string()).await;
    assert_eq!(live_sessions(&db, &acc.id).await, 1);
    let mut tx = db.begin().await.unwrap();
    let d = repo
        .disable_account(tx.conn(), &acc.id, now)
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(d.status, "DISABLED");
    assert_eq!(live_sessions(&db, &acc.id).await, 0);
    sqlx::query(
        "UPDATE admin_accounts SET failed_attempts = 5, failed_window_start = now(), \
         locked_until = now() + interval '1 hour' WHERE id = $1::uuid",
    )
    .bind(&acc.id)
    .execute(db.pool())
    .await
    .unwrap();
    let e = repo
        .enable_account(db.conn(), &acc.id, now)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(e.status, "ACTIVE");
    assert_eq!(e.failed_attempts, 0);
    assert!(e.failed_window_start.is_none() && e.locked_until.is_none());

    // reset_totp clears the authenticator and recovery codes and revokes the sessions.
    sqlx::query(
        "UPDATE admin_accounts SET totp_secret_enc = 's', totp_pending_enc = 'p', \
         totp_enabled_at = now(), totp_last_step = 7 WHERE id = $1::uuid",
    )
    .bind(&acc.id)
    .execute(db.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO admin_recovery_codes (id, admin_id, code_hash) VALUES ($1::uuid, $2::uuid, 'h')",
    )
    .bind(ids::new_string())
    .bind(&acc.id)
    .execute(db.pool())
    .await
    .unwrap();
    oxb_kernel_testkit::seed_staff_session(&db, &acc.id, &ids::new_string()).await;
    let mut tx = db.begin().await.unwrap();
    let r = repo
        .reset_totp(tx.conn(), &acc.id, now)
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    assert!(r.totp_secret_enc.is_none() && r.totp_pending_enc.is_none());
    assert!(r.totp_enabled_at.is_none());
    assert_eq!(live_sessions(&db, &acc.id).await, 0);
    let codes: i64 =
        sqlx::query_scalar("SELECT count(*) FROM admin_recovery_codes WHERE admin_id = $1::uuid")
            .bind(&acc.id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(codes, 0);

    // count_other_active_admins excludes the given id and non-admin or disabled accounts.
    let before = repo
        .count_other_active_admins(db.conn(), &creator)
        .await
        .unwrap();
    let admin2 = account(&oxb_kernel_testkit::email("a2"), "admin");
    repo.create_account(db.conn(), &admin2, &creator)
        .await
        .unwrap();
    assert_eq!(
        repo.count_other_active_admins(db.conn(), &creator)
            .await
            .unwrap(),
        before + 1
    );
    repo.disable_account(db.conn(), &admin2.id, now)
        .await
        .unwrap();
    assert_eq!(
        repo.count_other_active_admins(db.conn(), &creator)
            .await
            .unwrap(),
        before
    );
    assert_eq!(
        repo.count_other_active_admins(db.conn(), "nope")
            .await
            .unwrap(),
        0
    );
}

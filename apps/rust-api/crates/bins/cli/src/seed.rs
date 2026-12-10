//! The reference data of `oxb_bin_cli seed` placeholder legal
//! documents (v1, EN and VI), the default app config row, the development spot markets and the first admin (`ADMIN_EMAIL` /
//! `ADMIN_PASSWORD`). Idempotent: nothing that exists is changed. Staff roles and permissions are
//! code, not rows.

use anyhow::{Context, bail};
use oxb_infra_security::{Argon2idHasher, Hasher, Params};
use oxb_kernel_config::Config;
use oxb_kernel_core::enums::{AdminStatus, LegalDocumentType, RoleName};
use oxb_kernel_core::{ids, validate};
use oxb_kernel_db::Db;

const LEGAL_TITLES: [(LegalDocumentType, &str, &str); 3] = [
    (
        LegalDocumentType::Terms,
        "Terms of Service",
        "Điều khoản dịch vụ",
    ),
    (
        LegalDocumentType::Privacy,
        "Privacy Policy",
        "Chính sách quyền riêng tư",
    ),
    (
        LegalDocumentType::CommunityGuidelines,
        "Community Guidelines",
        "Quy tắc cộng đồng",
    ),
];

const LEGAL_BODY_EN: &str =
    "Placeholder published by the development seed. Replace it from Admin → Legal documents.";
const LEGAL_BODY_VI: &str =
    "Bản tạm do seed phát triển đăng. Hãy thay trong Admin → Tài liệu pháp lý.";

/// Writes the reference data in order: legal documents, app config, the first admin.
pub async fn reference(cfg: &Config) -> anyhow::Result<()> {
    let db = crate::migrate::db(cfg)?;
    legal_documents(&db).await.context("legal documents")?;
    app_config(&db).await.context("app config")?;
    spot_markets(&db).await.context("spot markets")?;
    mm_funds(&db, cfg.mm_bot.get("MM_MEMBER_ID"))
        .await
        .context("market-maker funds")?;
    match (
        cfg.auth.admin_email.as_deref().filter(|e| !e.is_empty()),
        cfg.auth
            .admin_password
            .as_ref()
            .map(|p| p.expose().as_str())
            .filter(|p| !p.is_empty()),
    ) {
        (Some(email), Some(password)) => admin(&db, email, password).await.context("admin")?,
        _ => tracing::info!("admin skipped: ADMIN_EMAIL / ADMIN_PASSWORD not set"),
    }
    db.close().await;
    Ok(())
}

/// A placeholder v1 of each document in EN and VI, only where that type and locale has none, so a
/// version published from the console is never overwritten (WEB-12c).
async fn legal_documents(db: &Db) -> anyhow::Result<()> {
    let mut created = 0;
    for (doc_type, en, vi) in LEGAL_TITLES {
        let doc_type = doc_type.as_str();
        for (locale, title, body) in [("en", en, LEGAL_BODY_EN), ("vi", vi, LEGAL_BODY_VI)] {
            let res = sqlx::query(
                "INSERT INTO legal_documents (id, type, locale, version, content) \
                 SELECT $1, $2, $3, '1', $4 \
                 WHERE NOT EXISTS (SELECT 1 FROM legal_documents WHERE type = $2 AND locale = $3)",
            )
            .bind(ids::new())
            .bind(doc_type)
            .bind(locale)
            .bind(format!("# {title}\n\n{body}"))
            .execute(db.pool())
            .await?;
            created += res.rows_affected();
        }
    }
    tracing::info!(placeholders_published = created, "legal documents");
    Ok(())
}

/// The single `default` row (APP-21); an existing row is never touched.
async fn app_config(db: &Db) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO app_configs (id, maintenance_enabled, updated_at) VALUES ('default', false, now()) \
         ON CONFLICT (id) DO NOTHING",
    )
    .execute(db.pool())
    .await?;
    tracing::info!("app config: default row present");
    Ok(())
}

/// The development spot markets BTCUSDT and ETHUSDT (XAD-21), where absent; the asset scales are
/// copied from the registry and an existing market is never changed.
async fn spot_markets(db: &Db) -> anyhow::Result<()> {
    // (symbol, base, quote, tick, step, min notional)
    const MARKETS: [(&str, &str, &str, &str, &str, &str); 2] = [
        ("BTCUSDT", "BTC", "USDT", "0.01", "0.0001", "5"),
        ("ETHUSDT", "ETH", "USDT", "0.01", "0.0001", "5"),
    ];
    let mut created = 0;
    for (symbol, base, quote, tick, step, notional) in MARKETS {
        let res = sqlx::query(
            "INSERT INTO spot_markets (symbol, base_asset_id, quote_asset_id, base_scale,              quote_scale, tick_size, step_size, min_notional)              SELECT $1, b.id, q.id, b.scale, q.scale, $4::numeric, $5::numeric, $6::numeric              FROM assets b, assets q WHERE b.code = $2 AND q.code = $3              ON CONFLICT (symbol) DO NOTHING",
        )
        .bind(symbol)
        .bind(base)
        .bind(quote)
        .bind(tick)
        .bind(step)
        .bind(notional)
        .execute(db.pool())
        .await?;
        created += res.rows_affected();
    }
    tracing::info!(created, "spot markets");
    Ok(())
}

/// What the market-maker member (`MM_MEMBER_ID`) is funded with (PAP-12): the wallet, the asset,
/// whole units, and the key of the entry. The futures wallet holds the margin of its perp quotes.
const MM_FUNDS: [(&str, &str, i64, &str); 4] = [
    ("spot", "USDT", 1_000_000, "seed:mm-funds:USDT"),
    ("spot", "BTC", 10, "seed:mm-funds:BTC"),
    ("spot", "ETH", 100, "seed:mm-funds:ETH"),
    ("futures", "USDT", 1_000_000, "seed:mm-funds:futures:USDT"),
];

/// Funds the market-maker member of PAP-12 in the spot and futures wallets of the real book: per
/// row of [`MM_FUNDS`], one balanced `transfer` entry that debits the system account `mm` and
/// credits the member's `available` account (LED-2, LED-3), under its key so a second run posts
/// nothing. Skipped without a valid `MM_MEMBER_ID`, read through the typed Config (`cfg.mm_bot`, so a value
/// only in `.env` counts); the id is the only setting it reads, no key or secret.
async fn mm_funds(db: &Db, member: Option<String>) -> anyhow::Result<()> {
    let Some(member) = member
        .and_then(|v| v.trim().parse::<uuid::Uuid>().ok())
        .filter(|m| !m.is_nil())
    else {
        tracing::info!("market-maker funds skipped: MM_MEMBER_ID not set");
        return Ok(());
    };
    let mut posted = 0;
    for (wallet, code, units, key) in MM_FUNDS {
        let mut tx = db.pool().begin().await?;
        let asset: Option<(uuid::Uuid, i16)> =
            sqlx::query_as("SELECT id, scale FROM assets WHERE code = $1 AND enabled")
                .bind(code)
                .fetch_optional(&mut *tx)
                .await?;
        let Some((asset_id, scale)) = asset else {
            tracing::warn!(
                asset = code,
                "market-maker funds: asset not in the registry"
            );
            continue;
        };
        let done: i64 =
            sqlx::query_scalar("SELECT count(*) FROM ledger_entries WHERE idempotency_key = $1")
                .bind(key)
                .fetch_one(&mut *tx)
                .await?;
        if done > 0 {
            continue;
        }
        let amount = sqlx::query_scalar::<_, String>(
            "SELECT ($1::numeric * power(10::numeric, $2::int))::text",
        )
        .bind(units.to_string())
        .bind(i32::from(scale))
        .fetch_one(&mut *tx)
        .await?;
        // the two accounts, opened with a zero balance row the first time
        let system_account = open_account(&mut tx, None, asset_id, wallet).await?;
        let member_account = open_account(&mut tx, Some(member), asset_id, wallet).await?;
        let entry = ids::new();
        let at: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("SELECT now()")
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO ledger_entries (id, idempotency_key, kind, reference, created_at) VALUES ($1, $2, 'transfer', 'seed:mm-funds', $3)")
            .bind(entry)
            .bind(key)
            .bind(at)
            .execute(&mut *tx)
            .await?;
        for (account, side) in [(system_account, "debit"), (member_account, "credit")] {
            sqlx::query("INSERT INTO ledger_postings (id, entry_id, account_id, asset_id, side, amount, created_at) VALUES ($1, $2, $3, $4, $5::text, $6::numeric, $7)")
                .bind(ids::new())
                .bind(entry)
                .bind(account)
                .bind(asset_id)
                .bind(side)
                .bind(&amount)
                .bind(at)
                .execute(&mut *tx)
                .await?;
            // credit-normal accounts: a credit raises the balance, a debit lowers it (LED-5)
            let op = if side == "credit" { "+" } else { "-" };
            sqlx::query(&format!("UPDATE ledger_balances SET balance = balance {op} $1::numeric, version = version + 1, updated_at = $2 WHERE account_id = $3"))
                .bind(&amount)
                .bind(at)
                .bind(account)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        posted += 1;
    }
    tracing::info!(posted, "market-maker funds");
    Ok(())
}

/// The credit-normal `available` account of `wallet` (`spot` or `futures`), real book: the member's, or the system
/// account `mm` when `member` is `None`; opened with a zero balance row the first time (LED-12).
async fn open_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    member: Option<uuid::Uuid>,
    asset_id: uuid::Uuid,
    wallet: &str,
) -> anyhow::Result<uuid::Uuid> {
    let existing: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT id FROM ledger_accounts WHERE owner_user_id IS NOT DISTINCT FROM $1          AND system_name IS NOT DISTINCT FROM $2 AND asset_id = $3 AND book = 'real'          AND wallet_type = $4 AND sub_balance = 'available'",
    )
    .bind(member)
    .bind(member.is_none().then_some("mm"))
    .bind(asset_id)
    .bind(wallet)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(id) = existing {
        return Ok(id);
    }
    let id = ids::new();
    sqlx::query(
        "INSERT INTO ledger_accounts (id, owner_user_id, system_name, asset_id, book, wallet_type,          sub_balance, normal_side) VALUES ($1, $2, $3, $4, 'real', $5, 'available', 'credit')",
    )
    .bind(id)
    .bind(member)
    .bind(member.is_none().then_some("mm"))
    .bind(asset_id)
    .bind(wallet)
    .execute(&mut **tx)
    .await?;
    sqlx::query("INSERT INTO ledger_balances (account_id, balance, version, updated_at) VALUES ($1, 0, 0, now())")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(id)
}

/// The first admin. An existing admin with that email is left alone, so this never resets a
/// password or an enrolled authenticator; TOTP is enrolled at the first sign-in.
async fn admin(db: &Db, email: &str, password: &str) -> anyhow::Result<()> {
    let email = validate::normalize_email(email);
    if password.chars().count() < oxb_app::ADMIN_PASSWORD_MIN_LENGTH {
        bail!(
            "ADMIN_PASSWORD needs at least {} characters",
            oxb_app::ADMIN_PASSWORD_MIN_LENGTH
        );
    }
    if !validate::email(&email) || email.contains(' ') {
        bail!("ADMIN_EMAIL is not an email");
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM admin_accounts WHERE email = $1")
        .bind(&email)
        .fetch_one(db.pool())
        .await?;
    if n > 0 {
        tracing::info!(%email, "admin already exists; nothing changed");
        return Ok(());
    }
    let hash = Argon2idHasher::new(Params::default())
        .hash(password)
        .map_err(|e| anyhow::anyhow!("hash: {e}"))?;
    sqlx::query(
        "INSERT INTO admin_accounts (id, email, password_hash, role, status, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, $5, now(), now())",
    )
    .bind(ids::new())
    .bind(&email)
    .bind(hash)
    .bind(RoleName::Admin.as_str())
    .bind(AdminStatus::Active.as_str())
    .execute(db.pool())
    .await?;
    tracing::info!(%email, "created admin; TOTP enrolment happens at first sign-in");
    Ok(())
}

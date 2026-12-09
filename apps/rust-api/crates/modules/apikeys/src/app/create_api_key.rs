use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_core::{AppError, FieldError, codes};
use uuid::Uuid;

use super::{ApiKey, UseCases, crypto};
use crate::domain::{self, IP_ALLOWLIST_MAX, MAX_PER_MEMBER};
use crate::infra::{self, NewKey};

/// The input of `createApiKey` (XAP-6).
#[derive(Debug, Clone)]
pub struct CreateApiKeyInput {
    pub member_id: Uuid,
    pub label: String,
    pub scopes: Vec<ApiKeyScope>,
    pub ip_allowlist: Vec<String>,
}

/// What `createApiKey` returns: the key and its secret, the only time the secret leaves the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateApiKey {
    pub key: ApiKey,
    pub secret_key: String,
}

/// The member's live keys are serialised on this lock while one is added (the cap of XAP-6).
fn member_lock(member_id: Uuid) -> i64 {
    const SALT: i64 = 0x0A91_4B5E_7C3D_2E1F;
    let b = member_id.as_bytes();
    i64::from_be_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]) ^ SALT
}

impl UseCases {
    /// Creates a key: label 1–64 after trimming, a non-empty set of `READ`/`TRADE`, at most 20
    /// allow-list addresses; at most 20 live keys per member; the secret is stored encrypted
    /// (XAP-3, XAP-6).
    ///
    /// # Errors
    /// 422 `VALIDATION_FAILED`, 409 `API_KEY_LIMIT`, a database or cipher error.
    pub async fn create_api_key(&self, input: CreateApiKeyInput) -> Result<CreateApiKey, AppError> {
        let mut bad = Vec::new();
        let label = domain::label(&input.label);
        if label.is_none() {
            bad.push(FieldError::new("body.label", "expected 1 to 64 characters"));
        }
        let mut scopes: Vec<ApiKeyScope> = Vec::new();
        for s in ApiKeyScope::ALL {
            if input.scopes.contains(s) {
                scopes.push(*s);
            }
        }
        if scopes.is_empty() {
            bad.push(FieldError::new(
                "body.scopes",
                "expected at least one of READ, TRADE",
            ));
        }
        let mut ips: Vec<String> = Vec::new();
        if input.ip_allowlist.len() > IP_ALLOWLIST_MAX {
            bad.push(FieldError::new(
                "body.ipAllowlist",
                "expected at most 20 addresses",
            ));
        }
        for (i, raw) in input.ip_allowlist.iter().enumerate() {
            match domain::canonical_ip(raw) {
                Some(ip) if !ips.contains(&ip) => ips.push(ip),
                Some(_) => {}
                None => bad.push(
                    FieldError::new(format!("body.ipAllowlist[{i}]"), "expected an IP address")
                        .with_value(raw.clone()),
                ),
            }
        }
        let Some(label) = label.filter(|_| bad.is_empty()) else {
            return Err(AppError::validation(bad));
        };

        let secret = domain::new_secret();
        let ciphertext = self.cipher.encrypt(&secret).map_err(crypto)?;
        let api_key = domain::new_api_key();
        let scope_strings: Vec<String> = scopes.iter().map(|s| s.as_str().to_owned()).collect();
        let now = self.clock.now();

        let mut tx = self.db.begin().await?;
        tx.advisory_lock(member_lock(input.member_id)).await?;
        if infra::count_live(tx.conn(), input.member_id).await? >= MAX_PER_MEMBER {
            tx.rollback().await?;
            return Err(AppError::conflict(
                codes::API_KEY_LIMIT,
                "a member has at most 20 live API keys",
            ));
        }
        let row = infra::insert(
            tx.conn(),
            &NewKey {
                id: Uuid::now_v7(),
                member_id: input.member_id,
                label: &label,
                api_key: &api_key,
                secret_ciphertext: &ciphertext,
                scopes: &scope_strings,
                ip_allowlist: &ips,
                created_at: now,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(CreateApiKey {
            key: row.into(),
            secret_key: secret,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: createApiKey rules (XAP-6)"]
    fn create_api_key_rules() {}
}

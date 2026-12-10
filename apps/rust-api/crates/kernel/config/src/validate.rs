//! Boot refusals (ENG-591, ENG-75, ENG-584, ENG-599, ENG-576).

use crate::{Config, ConfigError, DeployMode, Driver, EventLogDriver, SignerDriver};

/// The public half of the RS256 pair `.env.example` once shipped (ENG-576); its private half is
/// public, so production refuses it.
const SAMPLE_JWT_PUBLIC_KEY: &str = "LS0tLS1CRUdJTiBQVUJMSUMgS0VZLS0tLS0KTUlJQklqQU5CZ2txaGtpRzl3MEJBUUVGQUFPQ0FROEFNSUlCQ2dLQ0FRRUF0VjNyNEhVT3VwQ0RxRHVKUkFpRgo4TVRsWkVmbnJFQlZSYXZ4SEdncmRkYk4wOWthMnBCQmtreFd3ZG0wTE1CK1VRK0hISDdXZzFQL1FsVS9jQTRzCmo1WjdENlZKRllUWkFyYS9ULzhnQ2x4Vzg4dUdER25PWEVULzFodkpLbUhPVTdibnlLeDc5VlZwalQzdTFRRkYKQmdyeWdTbWZXUWROeXp0L0tEd1BBQmRUaSt5Y0ZDSGRSaGNHVENST2VOcEtzN3BaNHNFNXFmb2pEODcyeHRENAo4ampvZnQrTDN3NDFnVTlHMWFHNFFmZ0d1cnkwOFJOQUo1ZkpQcDVTYWhmU2EydU53dG42SytycEs3MThocVVMCmVoYUtGZTl4ZW5OaU1RRytCMXBjbDRKWHZkZmNWZSswaXMvOEs0ZlFpM0d3a0FOT213OHNrMFcvNllPMGdFM1UKVFFJREFRQUIKLS0tLS1FTkQgUFVCTElDIEtFWS0tLS0tCg==";

/// The deposit xpub of the public Anvil test mnemonic at `m/44'/60'/1'/0`, the dev value of
/// `.env.example` that matches the mock signer (WAL-10, WAL-30); anyone holds its private keys, so
/// production refuses it.
const TEST_DEPOSIT_XPUB: &str = "xpub6EFHUEbYV13535ChA9yg5xZTWowwFCmFoWnhLbwkd91xHoirGu89GTZwBSUBnBpFeY5EV2cgof8yuyDnkeGALcD8DgGYJSiQfkxKpunWTX1";

/// Sepolia, the only chain of v1 (WAL-1).
const SEPOLIA_CHAIN_ID: u64 = 11_155_111;

impl Config {
    pub(crate) fn validate(&self) -> Vec<ConfigError> {
        let mut errs = Vec::new();
        if self.is_production() {
            // ACC-197: the OTP secret only matters while emailed codes are on.
            let required: [(&'static str, bool); 6] = [
                (
                    "AUTH_OTP_SECRET",
                    self.auth.email_code_enabled && self.auth.otp_secret.is_none(),
                ),
                ("APP_ENCRYPTION_KEY", self.auth.encryption_key.is_none()),
                (
                    "MARKETING_UNSUBSCRIBE_SECRET",
                    self.mail.marketing_unsubscribe_secret.is_none(),
                ),
                ("JWT_PRIVATE_KEY", self.auth.jwt_private_key.is_none()),
                ("JWT_PUBLIC_KEY", self.auth.jwt_public_key.is_none()),
                ("BAN_LIST_SECRET", self.auth.ban_list_secret.is_none()),
            ];
            for (var, missing) in required {
                if missing {
                    errs.push(ConfigError::Required {
                        var,
                        when: "in production",
                    });
                }
            }
            if self
                .auth
                .jwt_public_key
                .as_ref()
                .is_some_and(|k| k.expose().trim() == SAMPLE_JWT_PUBLIC_KEY)
            {
                errs.push(ConfigError::Refused {
                    var: "JWT_PUBLIC_KEY",
                    reason: "is the sample key; generate a pair".into(),
                });
            }
            if self.signer.driver == SignerDriver::Mock {
                errs.push(ConfigError::Refused {
                    var: "SIGNER",
                    reason: "mock signs with public test keys; production needs remote (WAL-31)"
                        .into(),
                });
            }
            if self.signer.deposit_xpub.as_deref() == Some(TEST_DEPOSIT_XPUB) {
                errs.push(ConfigError::Refused {
                    var: "WALLET_DEPOSIT_XPUB",
                    reason: "is the xpub of the public Anvil test mnemonic (WAL-10, WAL-31)".into(),
                });
            }
            if self.faucet.enabled {
                errs.push(ConfigError::Refused {
                    var: "DEMO_FAUCET_ENABLED",
                    reason: "issues demo money; production never runs the faucet (FCT-2)".into(),
                });
            }
            // With emailed codes off (ACC-197) no mail carries a code, so a deployment without
            // email delivery may log its mails.
            if self.auth.email_code_enabled && self.mail.smtp_host.is_empty() {
                errs.push(ConfigError::Required {
                    var: "SMTP_HOST",
                    when: "in production (an empty one logs mails, one-time codes included)",
                });
            }
        }
        if !self.auth.password_enabled && !self.auth.email_code_enabled {
            errs.push(ConfigError::Refused {
                var: "AUTH_PASSWORD_ENABLED",
                reason: "is false and so is AUTH_EMAIL_CODE_ENABLED: members could not sign in; turn at least one on (ACC-197)".into(),
            });
        }
        self.validate_runtime(&mut errs);
        if self.drivers.deploy_mode == DeployMode::Cluster {
            for (var, d) in [
                ("CACHE_DRIVER", self.drivers.cache),
                ("PUBSUB_DRIVER", self.drivers.pubsub),
                ("QUEUE_DRIVER", self.drivers.queue),
            ] {
                if d != Driver::Redis {
                    errs.push(ConfigError::Refused {
                        var,
                        reason: "must be redis with DEPLOY_MODE=cluster".into(),
                    });
                }
            }
        }
        self.validate_market(&mut errs);
        if self.chain.chain_id != SEPOLIA_CHAIN_ID && !self.chain.allow_mainnet {
            errs.push(ConfigError::Refused {
                var: "CHAIN_ID",
                reason: "is not Sepolia (11155111); another chain needs WALLET_ALLOW_MAINNET=true and the `mainnet` build feature (WAL-1)".into(),
            });
        }
        if self.chain.watch_batch_blocks == 0 {
            errs.push(ConfigError::Invalid {
                var: "CHAIN_WATCH_BATCH_BLOCKS",
                value: "0".into(),
                reason: "must be at least 1".into(),
            });
        }
        if self.signer.driver == SignerDriver::Remote {
            if self.signer.remote_url.is_none() {
                errs.push(ConfigError::Required {
                    var: "SIGNER_REMOTE_URL",
                    when: "with SIGNER=remote",
                });
            }
            if self.signer.remote_secret.is_none() {
                errs.push(ConfigError::Required {
                    var: "SIGNER_REMOTE_SECRET",
                    when: "with SIGNER=remote",
                });
            }
        }
        if self.uses_redis() && self.redis.url.is_none() {
            errs.push(ConfigError::Required {
                var: "REDIS_URL",
                when: "when a driver is redis",
            });
        }
        errs
    }

    /// EXC-21, MKD-1..3, MKD-9, MKD-14: a cluster shares its event log on JetStream (an in-process log would
    /// split the index between processes; the URL check is the engine's) and the index settings
    /// are positive.
    fn validate_market(&self, errs: &mut Vec<ConfigError>) {
        let m = &self.market;
        if self.drivers.deploy_mode == DeployMode::Cluster
            && self.engine.eventlog_driver != EventLogDriver::Jetstream
        {
            errs.push(ConfigError::Refused {
                var: "EVENTLOG_DRIVER",
                reason: "must be jetstream with DEPLOY_MODE=cluster".into(),
            });
        }
        if m.index_stale_ms <= 0 {
            errs.push(ConfigError::Refused {
                var: "INDEX_STALE_MS",
                reason: "must be positive".into(),
            });
        }
        if m.index_outlier_bps == 0 {
            errs.push(ConfigError::Refused {
                var: "INDEX_OUTLIER_BPS",
                reason: "must be positive".into(),
            });
        }
        // MKD-9, MKD-14; the quorum against the feeds started and the weights against their
        // names are the marketdata engine's checks.
        for (var, ok) in [
            ("INDEX_QUORUM", m.index_quorum > 0),
            ("INDEX_MAX_JUMP_BPS", m.index_max_jump_bps > 0),
            ("INDEX_BREAKER_RESET_MS", m.index_breaker_reset_ms > 0),
            ("INDEX_MAX_SKEW_MS", m.index_max_skew_ms > 0),
        ] {
            if !ok {
                errs.push(ConfigError::Refused {
                    var,
                    reason: "must be positive".into(),
                });
            }
        }
    }

    /// ENG-599: every limit positive, statement timeout below the request deadline, the drain
    /// inside the shutdown budget, idle connections within the pool.
    fn validate_runtime(&self, errs: &mut Vec<ConfigError>) {
        let positive = |errs: &mut Vec<ConfigError>, var: &'static str, ok: bool| {
            if !ok {
                errs.push(ConfigError::Refused {
                    var,
                    reason: "must be positive".into(),
                });
            }
        };
        positive(
            errs,
            "SHUTDOWN_TIMEOUT_MS",
            !self.limits.shutdown_timeout.is_zero(),
        );
        positive(
            errs,
            "PASSWORD_HASH_MAX_WAIT_MS",
            !self.limits.password_hash_max_wait.is_zero(),
        );
        positive(
            errs,
            "REQUEST_TIMEOUT_MS",
            !self.limits.request_timeout.is_zero(),
        );
        positive(
            errs,
            "DB_STATEMENT_TIMEOUT_MS",
            !self.db.statement_timeout.is_zero(),
        );
        positive(errs, "DB_MAX_OPEN_CONNS", self.db.max_open_conns > 0);
        positive(
            errs,
            "DB_CONN_MAX_LIFETIME_S",
            !self.db.conn_max_lifetime.is_zero(),
        );
        positive(errs, "SNAPSHOT_EVERY", self.engine.snapshot_every > 0);
        positive(errs, "ENGINE_MAX_INFLIGHT", self.engine.max_inflight > 0);
        positive(
            errs,
            "SPOT_PLACE_TTL_S",
            !self.engine.spot_place_ttl.is_zero(),
        );
        positive(
            errs,
            "FUTURES_PLACE_TTL_S",
            !self.engine.futures_place_ttl.is_zero(),
        );
        for (var, bps) in [
            ("LIQ_FEE_BPS", self.engine.liq_fee_bps),
            ("LIQ_PARTIAL_BPS", self.engine.liq_partial_bps),
        ] {
            if bps > 10_000 {
                errs.push(ConfigError::Invalid {
                    var,
                    value: bps.to_string(),
                    reason: "bps between 0 and 10000".to_owned(),
                });
            }
        }
        if !(1..=1_000).contains(&self.engine.copy_max_slippage_bps) {
            errs.push(ConfigError::Invalid {
                var: "COPY_MAX_SLIPPAGE_BPS",
                value: self.engine.copy_max_slippage_bps.to_string(),
                reason: "bps between 1 and 1000".to_owned(),
            });
        }
        if self.engine.eventlog_driver == crate::EventLogDriver::Jetstream
            && self.engine.nats_url.is_none()
        {
            errs.push(ConfigError::Required {
                var: "NATS_URL",
                when: "when EVENTLOG_DRIVER is jetstream",
            });
        }
        positive(
            errs,
            "REALTIME_MAX_SOCKETS_PER_MEMBER",
            self.realtime.max_sockets_per_member > 0,
        );
        positive(errs, "WS_CLIENT_QUEUE", self.realtime.client_queue > 0);
        positive(
            errs,
            "API_RATE_ORDER_LIMIT",
            self.limits.api_rate_order_limit > 0,
        );
        positive(
            errs,
            "API_RATE_OTHER_LIMIT",
            self.limits.api_rate_other_limit > 0,
        );
        positive(errs, "WS_SLOW_MS", !self.realtime.slow_after.is_zero());
        positive(
            errs,
            "REALTIME_ANON_MAX_PER_IP",
            self.realtime.anon_max_per_ip > 0,
        );
        positive(
            errs,
            "REALTIME_ANON_MAX_TOTAL",
            self.realtime.anon_max_total > 0,
        );
        if self.limits.shutdown_drain >= self.limits.shutdown_timeout {
            errs.push(ConfigError::Refused {
                var: "SHUTDOWN_DRAIN_MS",
                reason: "must be below SHUTDOWN_TIMEOUT_MS".into(),
            });
        }
        if self.db.statement_timeout >= self.limits.request_timeout {
            errs.push(ConfigError::Refused {
                var: "DB_STATEMENT_TIMEOUT_MS",
                reason: "must be below REQUEST_TIMEOUT_MS".into(),
            });
        }
        if self.db.max_idle_conns > self.db.max_open_conns {
            errs.push(ConfigError::Refused {
                var: "DB_MAX_IDLE_CONNS",
                reason: "must be between 0 and DB_MAX_OPEN_CONNS".into(),
            });
        }
    }
}

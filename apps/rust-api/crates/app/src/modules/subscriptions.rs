//! Registration of `oxb_mod_subscriptions` (ENG-584): the store drivers built from the `Stores`
//! config (without credentials they answer STORE_UNAVAILABLE) and the accounts of the users module.

use std::sync::Arc;

use oxb_infra_storeverify::{Stores, appstore, googleplay};
use oxb_kernel_platform::{Deps, Module};
use oxb_mod_subscriptions::{Consumers, SubscriptionsModule};

use crate::adapters::SubscriptionsUsers;

fn secret(s: &Option<oxb_kernel_config::Secret<String>>) -> String {
    s.as_ref().map(|v| v.expose().clone()).unwrap_or_default()
}

/// The App Store and Google Play drivers of the config.
pub(crate) fn stores(deps: &Deps) -> Stores {
    let st = &deps.config.stores;
    Stores {
        app_store: Arc::new(appstore::AppStoreVerifier::with_clock(
            appstore::Config {
                bundle_id: st.app_store_bundle_id.clone().unwrap_or_default(),
                issuer_id: st.app_store_issuer_id.clone().unwrap_or_default(),
                key_id: st.app_store_key_id.clone().unwrap_or_default(),
                private_key: secret(&st.app_store_private_key),
                environment: st.app_store_environment.clone(),
                app_apple_id: st.app_store_app_apple_id.clone().unwrap_or_default(),
                root_certs: st.app_store_root_certs.clone(),
                accept_sandbox: st.app_store_accept_sandbox,
            },
            deps.clock.clone(),
        )),
        google_play: Arc::new(googleplay::GooglePlayVerifier::with_clock(
            googleplay::Config {
                package_name: st.google_play_package_name.clone().unwrap_or_default(),
                service_account: secret(&st.google_play_service_account),
                pubsub_audience: st.google_play_pubsub_audience.clone().unwrap_or_default(),
                pubsub_service_email: st
                    .google_play_pubsub_service_account_email
                    .clone()
                    .unwrap_or_default(),
            },
            deps.clock.clone(),
        )),
    }
}

pub(super) fn module(deps: &Deps) -> Box<dyn Module> {
    Box::new(SubscriptionsModule::new(
        deps,
        stores(deps),
        Consumers {
            accounts: Arc::new(SubscriptionsUsers::new(deps)),
        },
    ))
}

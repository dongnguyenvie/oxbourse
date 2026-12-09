//! `oxb_mod_appconfig_port`: what other modules may use of the appconfig module: DTOs only
//! (ENG-583). A consumer never depends on `oxb_mod_appconfig`; it declares the trait it needs in
//! its own crate, and `oxb_app` adapts `oxb_mod_appconfig::LegalProvider` to it in
//! `adapters/<consumer>_appconfig.rs`.

#![deny(missing_docs)]
/// The Terms and Privacy versions a member must have accepted (ACC-25..27); `"1"` for a type
/// with nothing published yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentVersions {
    /// Terms.
    pub terms: String,
    /// Privacy.
    pub privacy: String,
}

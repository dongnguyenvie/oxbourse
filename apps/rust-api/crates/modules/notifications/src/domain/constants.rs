//! Limits of the module (notifications.md).

use std::time::Duration;

/// The queue lane of the module's jobs and listeners (ENG-476).
pub const LANE: &str = "notifications";

/// NTF-3: message pushes in one conversation inside it collapse into one.
pub const MESSAGE_COLLAPSE_WINDOW: Duration = Duration::from_secs(60);

/// NTF-10: tokens not seen for this many days are purged.
pub const TOKEN_STALE_DAYS: i64 = 90;

/// Expo receipts are ready after about 15 minutes; checked once.
pub const RECEIPTS_DELAY: Duration = Duration::from_secs(15 * 60);

/// The longest push token and device id the operations accept.
pub const TOKEN_MAX: usize = 300;
pub const DEVICE_ID_MAX: usize = 200;

/// MKT-10: a member gets at most one campaign mail per this many days.
pub const FREQUENCY_CAP_DAYS: i64 = 7;

/// MKT-11: a campaign cannot be scheduled further ahead than this.
pub const MAX_SCHEDULE_AHEAD_DAYS: i64 = 30;

/// MKT-12: marketing mails per second across all workers.
pub const SENDS_PER_SECOND: u32 = 10;

/// The members the dispatch scans and creates deliveries for in one step.
pub const DISPATCH_BATCH: usize = 500;

/// MKT-8: a member still onboarding after this many hours is `ONBOARDING_UNFINISHED`.
pub const UNFINISHED_AFTER_HOURS: i64 = 24;

/// The largest page of `adminCampaigns`.
pub const MAX_PAGE_SIZE: usize = 100;

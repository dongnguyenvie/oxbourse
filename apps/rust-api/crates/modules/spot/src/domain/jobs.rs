//! Job names of the spot module (`<module>.<job-kebab>`, ENG-102) and their schedules (ENG-486).

/// `spot.sweep-pending-orders`: scheduled every minute (UTC), no payload; resolves the `pending`
/// orders whose place deadline plus [`super::PLACE_CLOCK_SKEW`] has passed against the command
/// log (SPT-14).
pub const SWEEP_PENDING_ORDERS: &str = "spot.sweep-pending-orders";

/// The id of the `sweep-pending-orders` schedule (ENG-486).
pub const SWEEP_PENDING_ORDERS_SCHEDULE: &str = "spot.sweep-pending-orders-schedule";

/// Every minute: an order the engine never saw is released within about a minute of its deadline.
pub const SWEEP_PENDING_ORDERS_CRON: &str = "* * * * *";

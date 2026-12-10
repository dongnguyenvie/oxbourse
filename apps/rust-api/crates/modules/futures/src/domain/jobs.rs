//! Job names of the futures module (`<module>.<job-kebab>`, ENG-588) and their schedules (ENG-588).

/// `futures.sweep-pending-orders`: scheduled every minute (UTC), no payload; resolves the
/// `pending` gateway orders whose place deadline plus [`super::PLACE_CLOCK_SKEW`] has passed
/// against the command log (FUT-12).
pub const SWEEP_PENDING_ORDERS: &str = "futures.sweep-pending-orders";

/// The id of the `sweep-pending-orders` schedule (ENG-588).
pub const SWEEP_PENDING_ORDERS_SCHEDULE: &str = "futures.sweep-pending-orders-schedule";

/// Every minute: an order the engine never saw is released within about a minute of its deadline.
pub const SWEEP_PENDING_ORDERS_CRON: &str = "* * * * *";

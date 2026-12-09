/**
 * Admin console vocabularies: staff accounts and the metrics dashboard (admin.md).
 * Stored as strings in the database and exposed as OpenAPI string enums by the API.
 */

export enum AdminStatus {
  ACTIVE = 'ACTIVE',
  DISABLED = 'DISABLED',
}

/** Metrics of the admin dashboard (admin.md "Metrics dashboard"). The value is stored in `daily_metrics.metric`. */
export enum AdminMetric {
  DAU = 'DAU',
  WAU = 'WAU',
  MAU = 'MAU',
  SIGN_UPS = 'SIGN_UPS',
  ONBOARDING_COMPLETIONS = 'ONBOARDING_COMPLETIONS',
  BANS = 'BANS',
  REVENUE = 'REVENUE',
}

/** How a metric's daily values make the period value of a KPI tile. */
export enum MetricAggregation {
  SUM = 'SUM',
  AVERAGE = 'AVERAGE',
  /** The latest day of the period that has a value. */
  LAST = 'LAST',
}

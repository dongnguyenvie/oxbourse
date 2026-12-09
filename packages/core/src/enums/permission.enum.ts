/**
 * Every grantable staff permission, in `resource:verb` form.
 *
 * RBAC covers staff only (admin console): members carry no
 * role. This enum is the single source of truth for permission keys — handlers
 * check a member (`@PoliciesGuard({ permissions: [PermissionKey.ADMIN_WRITE] })`),
 * the seed writes them into the `permissions` table, and roles grant a subset
 * (see ROLE_PERMISSIONS). Never write the raw string.
 *
 * The *value* is persisted (permissions.key) — renaming a member is safe,
 * changing its string value is a migration.
 */
export enum PermissionKey {
  // Members
  USER_READ = 'user:read',
  /** Email, identities, devices, IP. */
  USER_READ_PRIVATE = 'user:read_private',
  USER_WARN = 'user:warn',
  USER_SUSPEND = 'user:suspend',
  USER_BAN = 'user:ban',
  USER_RESTORE = 'user:restore',

  // Moderation queues
  REPORT_READ = 'report:read',
  REPORT_RESOLVE = 'report:resolve',
  FLAG_REVIEW = 'flag:review',
  /** Chat snapshots attached to a report. */
  EVIDENCE_READ = 'evidence:read',
  BAN_LIST_READ = 'ban_list:read',
  BAN_LIST_WRITE = 'ban_list:write',

  // Support and billing
  SUPPORT_READ = 'support:read',
  SUPPORT_REPLY = 'support:reply',
  SUBSCRIPTION_READ = 'subscription:read',

  // Metrics dashboard
  METRICS_READ = 'metrics:read',
  /** The revenue estimate on the metrics dashboard (ADM-44). */
  REVENUE_READ = 'revenue:read',

  // Admin — internal ops
  AUDIT_READ = 'audit:read',
  /** Versions, maintenance, legal. */
  APP_CONFIG_WRITE = 'app_config:write',
  /** Manage admins and roles. */
  ADMIN_WRITE = 'admin:write',
  /** Marketing email campaigns (notifications.md MKT-7..19). */
  CAMPAIGN_WRITE = 'campaign:write',
}

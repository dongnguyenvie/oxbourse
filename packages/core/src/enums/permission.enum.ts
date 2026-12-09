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

  // Ban list
  BAN_LIST_READ = 'ban_list:read',
  BAN_LIST_WRITE = 'ban_list:write',

  // Support
  SUPPORT_READ = 'support:read',
  SUPPORT_REPLY = 'support:reply',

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

  // Exchange (trading-admin.md XAD-1)
  /** Assets and networks: add, edit limits and fees, enable / disable (XAD-12). */
  EXCHANGE_ASSETS_WRITE = 'exchange:assets_write',
  /** Approve or reject withdrawals above the threshold (XAD-30). */
  EXCHANGE_WALLET_APPROVE = 'exchange:wallet_approve',
  /** Member balances, ledger entries, reconciliation runs and adjustments (XAD-31). */
  EXCHANGE_LEDGER_READ = 'exchange:ledger_read',
  /** Run reconciliation; request, approve and reject four-eyes adjustments (XAD-31). */
  EXCHANGE_LEDGER_ADJUST = 'exchange:ledger_adjust',
  /** Demo faucet: grant to a member, pause and resume, read the stats (FCT-20..23). */
  EXCHANGE_FAUCET_GRANT = 'exchange:faucet_grant',
  // Exchange
  /** Binary symbols: payout, limits, exposure, enable (XAD-20). */
  EXCHANGE_BINARY_WRITE = 'exchange:binary_write',
  /** Create, halt and resume markets (XAD-21). */
  EXCHANGE_MARKETS_WRITE = 'exchange:markets_write',
  /** Risk pages: positions near liquidation, liquidations, funding history, insurance fund (XAD-32). */
  EXCHANGE_RISK_READ = 'exchange:risk_read',
  /** Lead trader moderation: decide applications, suspend, hide, edit caps (CPY-50). */
  EXCHANGE_COPY_WRITE = 'exchange:copy_write',
}

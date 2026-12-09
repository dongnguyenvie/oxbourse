import { PermissionKey } from '../enums/permission.enum';
import { RoleName } from '../enums/role-name.enum';

/**
 * Which permissions each admin role grants: the only source of staff authority. The API guards
 * read it for the admin's role, and the admin console uses it for UI gating and nav.
 * Keys live in PermissionKey; roles in RoleName. Matches the RBAC table in spec admin.md.
 */

const MODERATOR_PERMS: PermissionKey[] = [
  PermissionKey.USER_READ,
  PermissionKey.USER_WARN,
  PermissionKey.USER_SUSPEND,
  PermissionKey.BAN_LIST_READ,
  PermissionKey.SUPPORT_READ,
  PermissionKey.SUPPORT_REPLY,
  PermissionKey.METRICS_READ,
];

// Strict superset of moderator: ban/restore, private data and internal ops.
const ADMIN_PERMS: PermissionKey[] = [
  ...MODERATOR_PERMS,
  PermissionKey.USER_READ_PRIVATE,
  PermissionKey.USER_BAN,
  PermissionKey.USER_RESTORE,
  PermissionKey.BAN_LIST_WRITE,
  PermissionKey.REVENUE_READ,
  PermissionKey.AUDIT_READ,
  PermissionKey.APP_CONFIG_WRITE,
  PermissionKey.ADMIN_WRITE,
  PermissionKey.CAMPAIGN_WRITE,
  PermissionKey.EXCHANGE_ASSETS_WRITE,
  PermissionKey.EXCHANGE_WALLET_APPROVE,
  PermissionKey.EXCHANGE_LEDGER_READ,
  PermissionKey.EXCHANGE_LEDGER_ADJUST,
  PermissionKey.EXCHANGE_FAUCET_GRANT,
  PermissionKey.EXCHANGE_MARKETS_WRITE,
  PermissionKey.EXCHANGE_RISK_READ,
  PermissionKey.EXCHANGE_COPY_WRITE,
  PermissionKey.EXCHANGE_BINARY_WRITE,
];

/** Role → the set of permissions it grants. */
export const ROLE_PERMISSIONS: Record<RoleName, PermissionKey[]> = {
  [RoleName.MODERATOR]: MODERATOR_PERMS,
  [RoleName.ADMIN]: ADMIN_PERMS,
};

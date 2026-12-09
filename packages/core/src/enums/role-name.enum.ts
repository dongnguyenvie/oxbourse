/**
 * An admin account's role (`admin_accounts.role`). A role grants a fixed PermissionKey set (see
 * ROLE_PERMISSIONS); ADMIN's set is a strict superset of MODERATOR's. Members of the app have no role.
 *
 * The *value* is persisted, so renaming a member is safe but changing its string value is a migration.
 */
export enum RoleName {
  MODERATOR = 'moderator',
  ADMIN = 'admin',
}

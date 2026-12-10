// Table ownership (ENG-567, ENG-129), shared by check:structure and check:migrations.

// Who owns each table of migrations/: the module (crates/modules/<name>) whose sqlx code may read
// and write it; `infra` marks a table of an infra component (the outbox relay). A module never
// queries another module's table: it asks through a consumer trait and the owner's *_port
// (ENG-567, ENG-583). A table with no owner here fails, so a new table declares one. An entry ending
// in `*` is a prefix.
export const TABLE_OWNERS = {
  admin: ['admin_*', 'daily_metrics'],
  appconfig: ['app_configs', 'legal_documents'],
  auth: ['identities', 'sessions', 'consents', 'member_passwords'],
  files: ['files'],
  notifications: [
    'push_tokens',
    // created by the baseline and dropped by 20261210200000 (OXB-14.45); the history still names it
    'notification_preferences',
    'marketing_consent*',
    'email_suppressions',
    'campaign*',
  ],
  support: ['support_requests'],
  users: ['users', 'data_exports'],
  assets: ['assets', 'asset_networks'],
  ledger: ['ledger_*'],
  paper: ['paper_accounts'],
  binary: ['binary_*'],
  marketdata: ['candles*', 'public_trades'],
  spot: ['spot_*'],
  apikeys: ['api_keys'],
  futures: ['futures_*'],
  wallet: ['wallet_*'],
  faucet: ['faucet_*'],
  copytrading: ['copy_*'],
  infra: ['outbox_events'],
};
export function ownerOf(table) {
  for (const [owner, names] of Object.entries(TABLE_OWNERS))
    for (const n of names) if (n.endsWith('*') ? table.startsWith(n.slice(0, -1)) : table === n) return owner;
  return null;
}

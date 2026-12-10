import { PermissionKey } from '@repo/core';
import type { RouteMap } from 'vue-router';

/**
 * Every path the typed router knows, from the files in app/pages (`experimental.typedPages`).
 * The Nitro project also compiles this file (server routes import the public paths) without the
 * router types; there `RoutePath` is `string` and any path passes.
 */
type RoutePath = RouteMap[keyof RouteMap]['path'];
type StaticPath = string extends RoutePath ? string : Exclude<RoutePath, `${string}:${string}`>;
type ParamPath = string extends RoutePath ? string : Exclude<RoutePath, StaticPath>;

/** A path that exists in app/pages: a typo or a removed page is a compile error (ENG-385). */
const page = <P extends StaticPath>(path: P): P => path;

/** A `[param]` page's path builder, from the pattern the typed router generates (`/admin/users/:id()`). */
const pageWith =
  <P extends ParamPath>(pattern: P) =>
  (value: string): string =>
    String(pattern).replace(/:\w+\(\)/, value);

/**
 * Centralized route path registry.
 * Prevents magic strings across the app.
 *
 * Nav entries carry an i18n key (`labelKey`), never the label itself: every
 * string the user reads comes from i18n/locales/*.json.
 */
export const ROUTES = {
  /** Anyone, signed in or not. */
  public: {
    home: page('/'),
    terms: page('/terms'),
    privacy: page('/privacy'),
    communityGuidelines: page('/community-guidelines'),
    support: page('/support'),
    maintenance: page('/maintenance'),
  },
  auth: {
    signIn: page('/sign-in'),
    /** New ToS / Privacy versions to accept (ACC-27). */
    consent: page('/sign-in/consent'),
    /** Restore an account pending deletion (ACC-62, WEB-30). */
    restore: page('/sign-in/restore'),
  },
  /** First-run profile setup; members in status ONBOARDING only. */
  onboarding: {
    home: page('/onboarding'),
  },
  /** The web version of the member app — needs a session. */
  app: {
    /** Where sign-in lands. */
    home: page('/app/home'),
    settings: page('/app/settings'),
    /** Download my data; the export-ready email links here (ACC-142). */
    settingsData: page('/app/settings/data'),
    wallet: page('/app/wallet'),
    /** The binary options screen of one index symbol, e.g. `BTCUSDT` (XUI-3). */
    tradeBinary: pageWith('/app/trade/binary/:symbol()'),
    /** Prefix of every binary screen: the nav item stays active on any symbol. */
    tradeBinaryPrefix: '/app/trade/binary',
    /** Prefix of every spot screen: the nav item stays active on any symbol. */
    tradeSpot: '/app/trade/spot',
    tradeSpotDetail: pageWith('/app/trade/spot/:symbol()'),
    /** Prefix of every futures screen: the nav item stays active on any symbol. */
    tradeFutures: '/app/trade/futures',
    tradeFuturesDetail: pageWith('/app/trade/futures/:symbol()'),
    /** Copy trading home: the leaderboard (XUI-18). */
    copy: page('/app/copy'),
    /** My copies: the member's copy wallets (XUI-20). */
    copyMine: page('/app/copy/me'),
    /** Lead dashboard (XUI-21). */
    copyLead: page('/app/copy/lead'),
    copyLeadTraderDetail: pageWith('/app/copy/:portfolioId()'),
  },
  /** Admin console — needs a session with an admin role. */
  admin: {
    /** Email + password, then TOTP (ACC-81, ACC-82); outside the console guard. */
    signIn: page('/admin/sign-in'),
    /** The signed-in admin's own password; forced while `mustChangePassword`. */
    account: page('/admin/account'),
    dashboard: page('/admin'),
    users: page('/admin/users'),
    userDetail: pageWith('/admin/users/:id()'),
    audit: page('/admin/audit'),
    metrics: page('/admin/metrics'),
    /** Binary symbols, rounds and pool P&L (XAD-20). */
    binary: page('/admin/binary'),
    support: page('/admin/support'),
    /** Versions, store URLs, maintenance (ADM-30). */
    settings: page('/admin/settings'),
    /** Legal document versions (ADM-31). */
    legal: page('/admin/legal'),
    /** Assets and networks (XAD-12). */
    assets: page('/admin/assets'),
    admins: page('/admin/admins'),
    ledger: page('/admin/ledger'),
    /** Withdrawals queue with four-eyes (XAD-30). */
    withdrawals: page('/admin/withdrawals'),
    faucet: page('/admin/faucet'),
    markets: page('/admin/markets'),
    futuresRisk: page('/admin/futures-risk'),
    copyTrading: page('/admin/copy-trading'),
  },
} as const;

export const APP_ROUTES_PREFIX = '/app';
export const ADMIN_ROUTES_PREFIX = '/admin';
export const ONBOARDING_ROUTES_PREFIX = '/onboarding';

/** Header nav on the public pages. */
export const PUBLIC_NAV = [
  { labelKey: 'nav.public.home', to: ROUTES.public.home },
  { labelKey: 'nav.public.communityGuidelines', to: ROUTES.public.communityGuidelines },
  { labelKey: 'nav.public.support', to: ROUTES.public.support },
] as const;

/** Footer links on the public pages. */
export const PUBLIC_FOOTER_LINKS = [
  { labelKey: 'nav.public.terms', to: ROUTES.public.terms },
  { labelKey: 'nav.public.privacy', to: ROUTES.public.privacy },
  { labelKey: 'nav.public.communityGuidelines', to: ROUTES.public.communityGuidelines },
  { labelKey: 'nav.public.support', to: ROUTES.public.support },
] as const;

/** The market the nav link opens: the seeded spot market. */
const DEFAULT_SPOT_SYMBOL = 'BTCUSDT';
/** The seeded perp market. */
const DEFAULT_PERP_SYMBOL = 'BTCUSDTPERP';

/**
 * The member app's tabs. Rendered as a
 * bottom tab bar on small screens and a left rail on desktop. `icon` is a
 * lucide-vue-next component name resolved by the nav components.
 */
export const APP_NAV = [
  { labelKey: 'nav.app.home', to: ROUTES.app.home, icon: 'House' },
  {
    labelKey: 'nav.app.trade',
    to: ROUTES.app.tradeSpotDetail(DEFAULT_SPOT_SYMBOL),
    match: ROUTES.app.tradeSpot,
    icon: 'CandlestickChart',
  },
  {
    labelKey: 'nav.app.futures',
    to: ROUTES.app.tradeFuturesDetail(DEFAULT_PERP_SYMBOL),
    match: ROUTES.app.tradeFutures,
    icon: 'TrendingUp',
  },
  { labelKey: 'nav.app.copy', to: ROUTES.app.copy, icon: 'Users' },
  {
    labelKey: 'nav.app.binary',
    to: ROUTES.app.tradeBinary('BTCUSDT'),
    match: ROUTES.app.tradeBinaryPrefix,
    icon: 'Timer',
  },
  { labelKey: 'nav.app.wallet', to: ROUTES.app.wallet, icon: 'Wallet' },
  { labelKey: 'nav.app.settings', to: ROUTES.app.settings, icon: 'Settings' },
] as const;

/** The `APP_NAV` labels in the bottom tab bar's first four cells (XUI-30, WSH-32). */
export const APP_TAB_KEYS = ['nav.app.home', 'nav.app.trade', 'nav.app.futures', 'nav.app.wallet'] as const;

/**
 * XUI-30: the bottom tab bar holds at most five cells, so labels never wrap on a 375 px phone:
 * four of `APP_NAV` and `More`, which opens a sheet with the rest of `APP_NAV`. `More` is active
 * when the route sits under one of the items it holds.
 */
export const APP_TABS = APP_NAV.filter((item) => (APP_TAB_KEYS as readonly string[]).includes(item.labelKey));
export const APP_MORE = APP_NAV.filter(
  (item) => !(APP_TAB_KEYS as readonly string[]).includes(item.labelKey),
);

/**
 * Admin console sidebar. `permission` is the one the screen needs (admin.md
 * Screens); the sidebar hides what the admin's role lacks and the admin guard
 * refuses the route (ADM-7). `null`: any admin.
 */
export const ADMIN_NAV = [
  { labelKey: 'nav.admin.dashboard', to: ROUTES.admin.dashboard, icon: 'LayoutDashboard', permission: null },
  { labelKey: 'nav.admin.users', to: ROUTES.admin.users, icon: 'Users', permission: PermissionKey.USER_READ },
  {
    labelKey: 'nav.admin.support',
    to: ROUTES.admin.support,
    icon: 'LifeBuoy',
    permission: PermissionKey.SUPPORT_READ,
  },
  {
    labelKey: 'nav.admin.metrics',
    to: ROUTES.admin.metrics,
    icon: 'LineChart',
    permission: PermissionKey.METRICS_READ,
  },
  {
    labelKey: 'nav.admin.binary',
    to: ROUTES.admin.binary,
    icon: 'CandlestickChart',
    permission: PermissionKey.METRICS_READ,
  },
  {
    labelKey: 'nav.admin.audit',
    to: ROUTES.admin.audit,
    icon: 'ScrollText',
    permission: PermissionKey.AUDIT_READ,
  },
  {
    labelKey: 'nav.admin.settings',
    to: ROUTES.admin.settings,
    icon: 'Settings',
    permission: PermissionKey.APP_CONFIG_WRITE,
  },
  {
    labelKey: 'nav.admin.legal',
    to: ROUTES.admin.legal,
    icon: 'FileText',
    permission: PermissionKey.APP_CONFIG_WRITE,
  },
  {
    labelKey: 'nav.admin.assets',
    to: ROUTES.admin.assets,
    icon: 'Coins',
    permission: PermissionKey.EXCHANGE_ASSETS_WRITE,
  },
  {
    labelKey: 'nav.admin.admins',
    to: ROUTES.admin.admins,
    icon: 'UserCog',
    permission: PermissionKey.ADMIN_WRITE,
  },
  {
    labelKey: 'nav.admin.ledger',
    to: ROUTES.admin.ledger,
    icon: 'BookOpenCheck',
    permission: PermissionKey.EXCHANGE_LEDGER_READ,
  },
  {
    labelKey: 'nav.admin.withdrawals',
    to: ROUTES.admin.withdrawals,
    icon: 'ArrowUpFromLine',
    permission: PermissionKey.EXCHANGE_WALLET_APPROVE,
  },
  {
    labelKey: 'nav.admin.faucet',
    to: ROUTES.admin.faucet,
    icon: 'Droplets',
    permission: PermissionKey.EXCHANGE_FAUCET_GRANT,
  },
  {
    labelKey: 'nav.admin.markets',
    to: ROUTES.admin.markets,
    icon: 'CandlestickChart',
    permission: PermissionKey.EXCHANGE_MARKETS_WRITE,
  },
  {
    labelKey: 'nav.admin.futuresRisk',
    to: ROUTES.admin.futuresRisk,
    icon: 'ShieldAlert',
    permission: PermissionKey.EXCHANGE_RISK_READ,
  },
  {
    labelKey: 'nav.admin.copyTrading',
    to: ROUTES.admin.copyTrading,
    icon: 'Users',
    permission: PermissionKey.EXCHANGE_COPY_WRITE,
  },
] as const;

import {
  ArrowUpFromLine,
  Coins,
  Droplets,
  BookOpenCheck,
  CandlestickChart,
  FileText,
  Wallet,
  LayoutDashboard,
  LifeBuoy,
  LineChart,
  ScrollText,
  ShieldAlert,
  Settings,
  House,
  Timer,
  TrendingUp,
  UserCog,
  Users,
} from 'lucide-vue-next';
import type { Component } from 'vue';
import type { ADMIN_NAV, APP_NAV } from '~/core/navigation/routes';

/** Resolves the icon names in APP_NAV — shared by the tab bar and the rail. */
export const APP_NAV_ICONS: Record<(typeof APP_NAV)[number]['icon'], Component> = {
  House,
  CandlestickChart,
  Wallet,
  Settings,
  Users,
  TrendingUp,
  Timer,
};

/** Resolves the icon names in ADMIN_NAV. */
export const ADMIN_NAV_ICONS: Record<(typeof ADMIN_NAV)[number]['icon'], Component> = {
  LayoutDashboard,
  Users,
  ScrollText,
  ShieldAlert,
  LifeBuoy,
  LineChart,
  Settings,
  FileText,
  UserCog,
  Coins,
  BookOpenCheck,
  ArrowUpFromLine,
  Droplets,
  CandlestickChart,
};

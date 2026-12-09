import {
  Ban,
  FileText,
  Flag,
  Gavel,
  Images,
  LayoutDashboard,
  LifeBuoy,
  LineChart,
  Mail,
  MessageCircle,
  ScrollText,
  Settings,
  ShieldAlert,
  House,
  UserCog,
  Users,
} from 'lucide-vue-next';
import type { Component } from 'vue';
import type { ADMIN_NAV, APP_NAV } from '~/core/navigation/routes';

/** Resolves the icon names in APP_NAV — shared by the tab bar and the rail. */
export const APP_NAV_ICONS: Record<(typeof APP_NAV)[number]['icon'], Component> = {
  House,
  Images,
  MessageCircle,
  Settings,
  Users,
};

/** Resolves the icon names in ADMIN_NAV. */
export const ADMIN_NAV_ICONS: Record<(typeof ADMIN_NAV)[number]['icon'], Component> = {
  LayoutDashboard,
  Flag,
  Gavel,
  ShieldAlert,
  Users,
  Ban,
  ScrollText,
  LifeBuoy,
  LineChart,
  Mail,
  Settings,
  FileText,
  UserCog,
};

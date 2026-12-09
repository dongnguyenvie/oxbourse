import type { Href } from 'expo-router';

type Params = Record<string, string>;

/**
 * ENG-108: every in-app navigation target. Paths carry no group prefix (`/welcome`, not
 * `/(auth)/welcome`); the URL is the public contract shared with deep links and push `url`s.
 */
export const routes = {
  root: '/',

  // (auth)
  welcome: '/welcome',
  consent: '/consent',
  email: '/email',
  phone: '/phone',
  code: (params: Params): Href => ({ pathname: '/code', params }),
  banned: (params: Params): Href => ({ pathname: '/banned', params }),
  restore: (params: Params): Href => ({ pathname: '/restore', params }),

  // (onboarding)
  onboarding: '/onboarding',

  // (tabs)
  home: '/home',
  chats: '/chat',
  gallery: '/gallery',

  // Root modals
  chat: (conversationId: string): Href => ({
    pathname: '/chat/[conversationId]',
    params: { conversationId },
  }),
  paywall: '/paywall',

  // Root stacks
  members: '/members',
  legal: (document: string): Href => ({ pathname: '/legal/[document]', params: { document } }),
  support: (category?: string): Href =>
    category ? { pathname: '/support', params: { category } } : '/support',
  settings: '/settings',
  settingsEmail: '/settings/email',
  settingsPhone: '/settings/phone',
  signInMethods: '/settings/sign-in-methods',
  notificationSettings: '/settings/notifications',
  dataExport: '/settings/data-export',
  deleteAccount: '/settings/delete-account',
} as const satisfies Record<string, Href | ((...args: never[]) => Href)>;

/**
 * Public API of the `settings` feature (R4, ENG-458): code outside `features/settings/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as SettingsAnalyticsSetting } from './components/analytics-setting.vue';
export { default as SettingsAppearanceSetting } from './components/appearance-setting.vue';
export { default as SettingsDataExportCard } from './components/data-export-card.vue';
export { default as SettingsDeleteAccountDialog } from './components/delete-account-dialog.vue';
export { default as SettingsEmailChangeDialog } from './components/email-change-dialog.vue';
export { default as SettingsLanguageSetting } from './components/language-setting.vue';
export { default as SettingsMarketingEmailSetting } from './components/marketing-email-setting.vue';
export { default as SettingsNotificationPreferencesSetting } from './components/notification-preferences-setting.vue';
export { default as SettingsPhoneChangeDialog } from './components/phone-change-dialog.vue';
export { default as SettingsSessionsList } from './components/sessions-list.vue';
export { default as SettingsSignInMethods } from './components/sign-in-methods.vue';
export { default as SettingsSignOutEverywhereDialog } from './components/sign-out-everywhere-dialog.vue';
export { useAccountSettings } from './composables/use-account-settings';
export { useMarketingEmail } from './composables/use-marketing-email';

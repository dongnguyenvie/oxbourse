/**
 * Public API of the `admin-campaigns` feature (R4, ENG-458): code outside `features/admin-campaigns/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export {
  CAMPAIGN_SEGMENTS,
  STATUS_VARIANT,
  campaignToForm,
  emptyCampaignForm,
  formToInput,
  isEditable,
} from './campaign-form';
export type { CampaignForm } from './campaign-form';
export { useAdminCampaign } from './composables/use-admin-campaign';
export { useAdminCampaigns } from './composables/use-admin-campaigns';
export type { AdminCampaignRow } from './composables/use-admin-campaigns';

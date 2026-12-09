/**
 * Public API of the "admin-copy-trading" feature (R4, ENG-458): the staff console of lead trader
 * moderation (CPY-50). The only entry point for code outside this folder; import from
 * '~/features/admin-copy-trading', never from a file inside it.
 */
export { REASON_MAX, STAFF_CAP_MAX } from './admin-copy-trading-types';
export type {
  ApplicationFilter,
  CopyLeadApplication,
  CopyLeadPortfolio,
  PortfolioFilter,
} from './admin-copy-trading-types';
export { useLeadApplications } from './composables/use-lead-applications';
export { useLeadPortfolios } from './composables/use-lead-portfolios';

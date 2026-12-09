import type {
  AdminLeadApplication,
  AdminLeadPortfolio,
  LeadApplicationStatus,
  LeadPortfolioStatus,
} from '~/core/api/__generated__/admin/models';

/** A lead trader application in the staff queue (CPY-50). */
export type CopyLeadApplication = AdminLeadApplication;
/** A lead portfolio with its moderation state (CPY-50). */
export type CopyLeadPortfolio = AdminLeadPortfolio;

/** The status filter of the applications queue; `''` is every status. */
export type ApplicationFilter = LeadApplicationStatus | '';
/** The status filter of the portfolio list; `''` is every status. */
export type PortfolioFilter = LeadPortfolioStatus | '';

/** Longest staff reason, shown to the lead trader (CPY-50). */
export const REASON_MAX = 500;
/** The ceiling of the staff cap on max copiers (CPY-3). */
export const STAFF_CAP_MAX = 1000;

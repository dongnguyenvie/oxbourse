/**
 * Public API of the `admin-queues` feature (R4, ENG-458): code outside `features/admin-queues/` imports
 * only from here. Add an export when another feature, a view or a layout needs it; never
 * re-export a file with import side effects, a heavy library or server-only code.
 */
export { default as AdminQueuesAppealDecisionDialog } from './components/appeal-decision-dialog.vue';
export { default as AdminQueuesDismissDialog } from './components/dismiss-dialog.vue';
export { default as AdminQueuesReportEvidence } from './components/report-evidence.vue';
export { useAdminReport } from './composables/use-admin-report';
export type { AdminReportDetail } from './composables/use-admin-report';
export { useAppealQueue } from './composables/use-appeal-queue';
export type { AppealQueueRow } from './composables/use-appeal-queue';
export { useFlagQueue } from './composables/use-flag-queue';
export type { FlagQueueRow } from './composables/use-flag-queue';
export { useQueueAge } from './composables/use-queue-age';
export { useQueueClaim } from './composables/use-queue-claim';
export { useReportQueue } from './composables/use-report-queue';
export type { ReportQueueRow } from './composables/use-report-queue';
export { useResolveReport } from './composables/use-resolve-report';
export { fetchQueueCounts, nextOpenReportId } from './queue-api';
export type { QueueCounts } from './queue-api';
export { openReportCount, percent, statusCount } from './queue-format';

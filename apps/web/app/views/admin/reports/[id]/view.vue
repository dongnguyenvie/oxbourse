<script setup lang="ts">
import { PermissionKey } from '@repo/core';
import { ArrowLeft } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { MemberStatus, ModerationActionType, QueueItemType, ReportReason, ReportStatus } from '@repo/core';
import {
  useAdminErrorMessage,
  useAdminFormat,
  ACTION_PERMISSION,
  REPORT_REASON_SANCTION,
  availableActions,
  useAdminPermissions,
  useAdminSessionStore,
} from '~/features/admin';
import {
  useAdminReport,
  useQueueClaim,
  nextOpenReportId,
  AdminQueuesDismissDialog,
  AdminQueuesReportEvidence,
} from '~/features/admin-queues';
import CaseCard from './case-card.vue';
import ReportHeader from './report-header.vue';
import SanctionsCard from './sanctions-card.vue';
import TargetReportsCard from './target-reports-card.vue';
import { computed, ref } from 'vue';
import { useHead, useI18n, useRoute, useRouter } from '#imports';
import { NuxtLink } from '#components';
import { pushAlert } from '~/core/shell/alerts-store';
import { AdminUsersActionDialog } from '~/features/admin-users';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { parseEnum } from '~/shared/utils/parse-enum';

/**
 * Report case (admin.md Screens, MOD-14, ADM-28): reporter and target, reasons,
 * details, every open report on the target, the evidence; Dismiss or Take
 * action. The report is claimed while open (MOD-12); Next moves to the next
 * open report in queue order, keeping the queue's query (read here, not a prop).
 */
const props = defineProps<{ id: string }>();

const route = useRoute();
const router = useRouter();
const { t } = useI18n();
const { can } = useAdminPermissions();
const store = useAdminSessionStore();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();

const id = computed(() => props.id);
const reasonFilter = computed(() => parseEnum(route.query.reason, ReportReason));
const { report, loading, failure } = useAdminReport(id);

const isOpen = computed(
  () => report.value?.status === ReportStatus.OPEN || report.value?.status === ReportStatus.IN_REVIEW,
);
const canResolve = computed(() => can(PermissionKey.REPORT_RESOLVE));
const claim = useQueueClaim(QueueItemType.REPORT, () => (canResolve.value && isOpen.value ? id.value : null));

useHead({ title: () => t('admin.queues.report.detailTitle', { id: id.value.slice(0, 8) }) });

const targetName = computed(() => report.value?.targetFirstName ?? t('admin.detail.noName'));
const decidable = computed(() => isOpen.value && canResolve.value && !claim.heldBy.value);
const targetStatus = computed(() => parseEnum(report.value?.targetStatus, MemberStatus));
const actions = computed(() =>
  targetStatus.value
    ? availableActions(targetStatus.value)
        .filter((action) => action !== ModerationActionType.RESTORE)
        .filter((action) => can(ACTION_PERMISSION[action] ?? null))
    : [],
);

/** QA-13: the count includes this report, the table below does not. */
const otherOpenCount = computed(() =>
  Math.max(0, (report.value?.targetOpenReports ?? 0) - (isOpen.value ? 1 : 0)),
);

const dismissOpen = ref(false);
const actionOpen = ref(false);
const action = ref<ModerationActionType | null>(null);
const presetReason = computed(() => {
  const first = report.value?.reasons?.[0];
  return first ? REPORT_REASON_SANCTION[first as ReportReason] : null;
});
function takeAction(type: ModerationActionType) {
  action.value = type;
  actionOpen.value = true;
}

const movingOn = ref(false);
async function next() {
  movingOn.value = true;
  const nextId = await nextOpenReportId(id.value, reasonFilter.value, store.admin?.id ?? null);
  movingOn.value = false;
  if (nextId) {
    await router.push({ path: ROUTES.admin.reportDetail(nextId), query: route.query });
    return;
  }
  pushAlert(t('admin.queues.report.queueEmpty'), { status: 'success' });
  await router.push({ path: ROUTES.admin.reports, query: { reason: reasonFilter.value ?? undefined } });
}

/** The decision ended the claim server-side (MOD-12a); move on to the next item. */
function decided() {
  claim.forget();
  void next();
}
</script>

<template>
  <section class="w-full space-y-4">
    <NuxtLink
      :to="{ path: ROUTES.admin.reports, query: { reason: reasonFilter ?? undefined } }"
      class="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
    >
      <ArrowLeft class="size-4" /> {{ $t('admin.queues.report.back') }}
    </NuxtLink>

    <SharedSpinner v-if="loading" pane />
    <Alert v-else-if="failure && !report" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <template v-else-if="report">
      <ReportHeader
        :report="report"
        :target-name="targetName"
        :decidable="decidable"
        :actions="actions"
        :moving-on="movingOn"
        @dismiss="dismissOpen = true"
        @take-action="takeAction"
        @next="next"
      />

      <Alert v-if="claim.heldBy.value" variant="destructive">
        <AlertDescription>
          {{
            $t('admin.queues.claim.heldByUntil', {
              name: claim.heldBy.value.moderatorName,
              until: formatDateTime(claim.heldBy.value.expiresAt),
            })
          }}
        </AlertDescription>
      </Alert>
      <Alert v-else-if="claim.failure.value" variant="destructive">
        <AlertDescription>{{ errorMessage(claim.failure.value) }}</AlertDescription>
      </Alert>

      <div class="grid gap-4 lg:grid-cols-2">
        <CaseCard :report="report" :target-name="targetName" />
        <TargetReportsCard
          :report="report"
          :target-name="targetName"
          :other-open-count="otherOpenCount"
          @open="(otherId) => router.push({ path: ROUTES.admin.reportDetail(otherId), query: route.query })"
        />
        <SanctionsCard :report="report" />
      </div>

      <h2 class="pt-2 text-lg font-semibold">{{ $t('admin.queues.evidence.heading') }}</h2>
      <AdminQueuesReportEvidence
        :evidence="report.evidence"
        :reporter-id="report.reporterId"
        :reported-id="report.reportedId"
        :target-name="targetName"
      />

      <AdminQueuesDismissDialog v-model:open="dismissOpen" :report-id="report.id" @done="decided" />
      <AdminUsersActionDialog
        v-model:open="actionOpen"
        :user-id="report.reportedId"
        :action="action"
        :report-id="report.id"
        :preset-reason="presetReason"
        @done="decided"
      />
    </template>
  </section>
</template>

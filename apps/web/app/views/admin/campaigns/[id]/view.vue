<script setup lang="ts">
import { ArrowLeft } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { CampaignStatus, Locale } from '@repo/core';
import { useAdminErrorMessage } from '~/features/admin';
import {
  useAdminCampaign,
  type AdminCampaignRow,
  STATUS_VARIANT,
  campaignToForm,
  emptyCampaignForm,
  formToInput,
  isEditable,
  type CampaignForm,
} from '~/features/admin-campaigns';
import type { ApiFailure } from '~/core/api/api-errors';
import CampaignFormSection from './campaign-form-section.vue';
import CancelDialog from './cancel-dialog.vue';
import CampaignStats from './campaign-stats.vue';
import PreviewDialog from './preview-dialog.vue';
import ScheduleDialog from './schedule-dialog.vue';
import { computed, onMounted, ref, watch } from 'vue';
import { useHead, useI18n, useRouter } from '#imports';
import { NuxtLink } from '#components';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedLoadError from '~/shared/components/load-error.vue';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';

/**
 * Campaign editor (admin.md ADM-34, notifications.md MKT-7..13). `new` creates a draft.
 * Preview, test send and schedule work on the saved draft, so they save pending edits first.
 * Scheduled campaigns can be cancelled (back to draft); sending / sent ones are read-only.
 */
const props = defineProps<{ id: string }>();

const { t } = useI18n();
const router = useRouter();
const errorMessage = useAdminErrorMessage();
const campaigns = useAdminCampaign();

const isNew = computed(() => props.id === 'new');

const campaign = ref<AdminCampaignRow | null>(null);
const form = ref<CampaignForm>(emptyCampaignForm());
const saved = ref(JSON.stringify(form.value));
const loading = ref(false);
const loadFailure = ref<ApiFailure | null>(null);
const busy = ref(false);
const locale = ref<Locale>(Locale.EN);

const editable = computed(() => isEditable(campaign.value));
const dirty = computed(() => JSON.stringify(form.value) !== saved.value);
const complete = computed(() => {
  const f = form.value;
  return !!(f.name.trim() && f.subjectEn.trim() && f.subjectVi.trim() && f.bodyEn.trim() && f.bodyVi.trim());
});

useHead({
  title: () => campaign.value?.name ?? t('admin.campaigns.title'),
});

function apply(row: AdminCampaignRow) {
  campaign.value = row;
  form.value = campaignToForm(row);
  saved.value = JSON.stringify(form.value);
}

async function load() {
  if (isNew.value) return;
  loading.value = true;
  const result = await campaigns.get(props.id);
  loading.value = false;
  loadFailure.value = result.failure;
  if (result.data) apply(result.data);
}
onMounted(load);

// MKT-8: live audience size for the chosen segment.
const audience = ref<number | null>(null);
watch(
  () => form.value.segment,
  async (segment) => {
    audience.value = null;
    const result = await campaigns.audience(segment);
    if (!result.failure && form.value.segment === segment) audience.value = result.data;
  },
  { immediate: true },
);

function fail(failure: ApiFailure) {
  pushAlert(errorMessage(failure) ?? '', { status: 'error' });
}

/** Creates or updates the draft; the failure (already shown) when the API refused. */
async function save(): Promise<ApiFailure | null> {
  const input = formToInput(form.value);
  busy.value = true;
  const result = await campaigns.save(campaign.value?.id ?? null, input);
  busy.value = false;
  if (result.failure) {
    fail(result.failure);
    return result.failure;
  }
  const row = result.data;
  const created = !campaign.value;
  apply(row);
  if (created) await router.replace(ROUTES.admin.campaignDetail(row.id));
  return null;
}

async function saveClicked() {
  if (!(await save())) pushAlert(t('admin.campaigns.saved'), { status: 'success' });
}

async function ensureSaved(): Promise<string | null> {
  if (!campaign.value || dirty.value) {
    if (await save()) return null;
  }
  return campaign.value?.id ?? null;
}

// Preview (MKT-7): the rendered email for the current locale tab.
const previewHtml = ref<string | null>(null);
const previewSubject = ref('');
const previewOpen = computed({
  get: () => previewHtml.value !== null,
  set: (value: boolean) => {
    if (!value) previewHtml.value = null;
  },
});

async function preview() {
  const campaignId = editable.value ? await ensureSaved() : campaign.value?.id;
  if (!campaignId) return;
  busy.value = true;
  const result = await campaigns.preview(campaignId, locale.value);
  busy.value = false;
  if (result.failure) return fail(result.failure);
  previewSubject.value = result.data.subject;
  previewHtml.value = result.data.html;
}

// Test send (MKT-13): to the signed-in admin's own address.
async function testSend() {
  const campaignId = editable.value ? await ensureSaved() : campaign.value?.id;
  if (!campaignId) return;
  busy.value = true;
  const failure = await campaigns.testSend(campaignId, locale.value);
  busy.value = false;
  if (failure) return fail(failure);
  pushAlert(t('admin.campaigns.testSent'), { status: 'success' });
}

// Schedule (MKT-11): the dialog picks the moment.
const scheduleOpen = ref(false);

async function confirmSchedule(at: Date) {
  const campaignId = await ensureSaved();
  if (!campaignId) return;
  busy.value = true;
  const result = await campaigns.schedule(campaignId, at.toISOString());
  busy.value = false;
  scheduleOpen.value = false;
  if (result.failure) return fail(result.failure);
  apply(result.data);
  pushAlert(t('admin.campaigns.scheduled'), { status: 'success' });
}

const cancelOpen = ref(false);
async function confirmCancel() {
  if (!campaign.value) return;
  busy.value = true;
  const result = await campaigns.cancel(campaign.value.id);
  busy.value = false;
  cancelOpen.value = false;
  if (result.failure) return fail(result.failure);
  apply(result.data);
  pushAlert(t('admin.campaigns.cancelled'), { status: 'success' });
}
</script>

<template>
  <section class="w-full max-w-5xl space-y-4">
    <NuxtLink
      :to="ROUTES.admin.campaigns"
      class="inline-flex items-center gap-1 text-sm text-muted-foreground hover:underline"
    >
      <ArrowLeft class="size-4" />{{ $t('admin.campaigns.title') }}
    </NuxtLink>

    <SharedSpinner v-if="loading" pane />
    <SharedLoadError
      v-else-if="loadFailure"
      :message="errorMessage(loadFailure) ?? undefined"
      @retry="load"
    />

    <template v-else>
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-3">
          <h1 class="text-2xl font-extrabold">{{ campaign?.name ?? $t('admin.campaigns.new') }}</h1>
          <Badge v-if="campaign" v-bind="STATUS_VARIANT[campaign.status]">{{
            $t(`admin.campaigns.status.${campaign.status}`)
          }}</Badge>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button
            v-if="campaign?.status === CampaignStatus.SCHEDULED"
            variant="outline"
            :disabled="busy"
            @click="cancelOpen = true"
          >
            {{ $t('admin.campaigns.cancel') }}
          </Button>
          <template v-if="editable">
            <Button
              variant="outline"
              :disabled="busy || !complete || (!dirty && !!campaign)"
              @click="saveClicked"
            >
              {{ $t('admin.campaigns.save') }}
            </Button>
            <Button :disabled="busy || !complete" @click="scheduleOpen = true">{{
              $t('admin.campaigns.schedule')
            }}</Button>
          </template>
        </div>
      </div>

      <CampaignStats v-if="campaign && !editable" :campaign="campaign" />

      <CampaignFormSection
        v-model:form="form"
        v-model:locale="locale"
        :editable="editable"
        :audience="audience"
        :busy="busy"
        :complete="complete"
        @preview="preview"
        @test-send="testSend"
      />
    </template>

    <PreviewDialog
      v-model:open="previewOpen"
      :html="previewHtml"
      :subject="previewSubject"
      :locale="locale"
    />

    <ScheduleDialog
      v-model:open="scheduleOpen"
      :audience="audience"
      :segment="form.segment"
      :busy="busy"
      @confirm="confirmSchedule"
    />

    <CancelDialog v-model:open="cancelOpen" :busy="busy" @confirm="confirmCancel" />
  </section>
</template>

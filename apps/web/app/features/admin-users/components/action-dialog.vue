<script setup lang="ts">
import { ModerationActionType } from '@repo/core';
import type { SanctionInput } from '~/core/api/__generated__/admin/models';
import type { ApiFailure } from '~/core/api/api-errors';
import { useResolveReport } from '~/features/admin-queues';
import { useModerateUser } from '../composables/use-moderate-user';
import { useAdminErrorMessage, SANCTION_REASONS, SANCTION_RULES } from '~/features/admin';
import { computed, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Textarea } from '~/shared/ui/textarea';

/**
 * Warn / suspend / ban / restore (ADM-13, MOD-16): reason key
 * and a note of at least 10 characters (plus the days for a suspension), then a confirm step that states the effect.
 * With `reportId` it is the report's Take action (ADM-28): the reason starts at
 * `presetReason` and the sanction goes through `adminResolveReport`, closing every
 * open report on the member.
 */
const props = defineProps<{
  userId: string;
  action: ModerationActionType | null;
  reportId?: string | null;
  presetReason?: string | null;
}>();
const emit = defineEmits<{ done: [] }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { takeAction } = useResolveReport();
const { moderate } = useModerateUser();

const reason = ref<string>('');
const note = ref('');
const days = ref<number>(7);
const confirming = ref(false);
const saving = ref(false);
const failure = ref<ApiFailure | null>(null);

const kind = computed(() => props.action?.toLowerCase() ?? 'warn');
const isSuspend = computed(() => props.action === ModerationActionType.SUSPEND);
const daysValid = computed(
  () =>
    !isSuspend.value ||
    (Number.isInteger(days.value) &&
      days.value >= SANCTION_RULES.suspendDaysMin &&
      days.value <= SANCTION_RULES.suspendDaysMax),
);
const noteLength = computed(() => note.value.trim().length);
const valid = computed(
  () => reason.value !== '' && noteLength.value >= SANCTION_RULES.noteMin && daysValid.value,
);

watch(open, (isOpen) => {
  if (!isOpen) return;
  reason.value = props.presetReason ?? '';
  note.value = '';
  days.value = 7;
  confirming.value = false;
  failure.value = null;
});

async function submit() {
  if (!props.action || !valid.value) return;
  saving.value = true;
  const sanction: SanctionInput = {
    type: props.action as SanctionInput['type'],
    reason: reason.value,
    days: isSuspend.value ? days.value : undefined,
  };
  failure.value = props.reportId
    ? await takeAction(props.reportId, sanction, note.value.trim())
    : await moderate(props.userId, sanction, note.value.trim());
  saving.value = false;
  if (failure.value) {
    confirming.value = false;
    return;
  }
  open.value = false;
  pushAlert(t(`admin.actions.${kind.value}.done`), { status: 'success' });
  emit('done');
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-lg">
      <DialogHeader>
        <DialogTitle>{{ $t(`admin.actions.${kind}.title`) }}</DialogTitle>
        <DialogDescription>{{ $t(`admin.actions.${kind}.intro`) }}</DialogDescription>
      </DialogHeader>

      <template v-if="!confirming">
        <div class="grid gap-2">
          <Label for="admin-action-reason">{{ $t('admin.actions.reason') }}</Label>
          <Select v-model="reason">
            <SelectTrigger id="admin-action-reason" class="w-full">
              <SelectValue :placeholder="$t('admin.actions.reasonPlaceholder')" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem v-for="key in SANCTION_REASONS" :key="key" :value="key">
                {{ $t(`admin.reasons.${key}`) }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>

        <div v-if="isSuspend" class="grid gap-2">
          <Label for="admin-action-days">{{ $t('admin.actions.days') }}</Label>
          <Input
            id="admin-action-days"
            v-model.number="days"
            type="number"
            class="w-32"
            :min="SANCTION_RULES.suspendDaysMin"
            :max="SANCTION_RULES.suspendDaysMax"
          />
          <SharedFormError
            v-if="!daysValid"
            :message="
              $t('admin.actions.daysRange', {
                min: SANCTION_RULES.suspendDaysMin,
                max: SANCTION_RULES.suspendDaysMax,
              })
            "
          />
        </div>

        <div class="grid gap-2">
          <div class="flex items-baseline justify-between">
            <Label for="admin-action-note">{{ $t('admin.actions.note') }}</Label>
            <span class="text-xs text-muted-foreground">{{ noteLength }} / {{ SANCTION_RULES.noteMax }}</span>
          </div>
          <Textarea id="admin-action-note" v-model="note" rows="4" :maxlength="SANCTION_RULES.noteMax" />
          <p class="text-xs text-muted-foreground">
            {{ $t('admin.actions.noteHint', { min: SANCTION_RULES.noteMin }) }}
          </p>
        </div>
      </template>

      <div v-else class="space-y-2 rounded-md border border-destructive/30 bg-destructive/5 p-3 text-sm">
        <p class="font-medium">{{ $t('admin.actions.confirmTitle') }}</p>
        <p>
          {{ $t(`admin.actions.${kind}.effect`, { days }) }}
        </p>
        <p class="text-muted-foreground">
          {{ $t('admin.actions.reason') }}: {{ $t(`admin.reasons.${reason}`) }}
        </p>
        <p v-if="reportId">{{ $t('admin.queues.report.closesAll') }}</p>
      </div>

      <SharedFormError v-if="failure" :message="errorMessage(failure)" />

      <DialogFooter class="gap-2">
        <Button v-if="confirming" variant="outline" :disabled="saving" @click="confirming = false">{{
          $t('admin.actions.back')
        }}</Button>
        <Button v-else variant="outline" @click="open = false">{{ $t('admin.actions.cancel') }}</Button>
        <Button v-if="!confirming" :disabled="!valid" @click="confirming = true">{{
          $t('admin.actions.continue')
        }}</Button>
        <Button
          v-else
          :variant="action === ModerationActionType.RESTORE ? 'default' : 'destructive'"
          :disabled="saving"
          @click="submit"
        >
          {{ $t(`admin.actions.${kind}.confirm`) }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

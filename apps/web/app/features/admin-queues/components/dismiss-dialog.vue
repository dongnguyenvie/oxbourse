<script setup lang="ts">
import { DismissReason } from '@repo/core';
import { useAdminErrorMessage, SANCTION_RULES } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { useResolveReport } from '../composables/use-resolve-report';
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
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Textarea } from '~/shared/ui/textarea';

/**
 * Dismiss a report (MOD-15, MOD-31): `no_action` or `not_a_violation` (which
 * lowers the reporter's trust, SAF-17) and a note of at least 10 characters.
 * Closes this report only.
 */
const props = defineProps<{ reportId: string }>();
const emit = defineEmits<{ done: [] }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { dismiss } = useResolveReport();

const dismissReason = ref<DismissReason>(DismissReason.NO_ACTION);
const note = ref('');
const saving = ref(false);
const failure = ref<ApiFailure | null>(null);
const noteLength = computed(() => note.value.trim().length);

watch(open, (isOpen) => {
  if (!isOpen) return;
  dismissReason.value = DismissReason.NO_ACTION;
  note.value = '';
  failure.value = null;
});

async function submit() {
  if (noteLength.value < SANCTION_RULES.noteMin) return;
  saving.value = true;
  failure.value = await dismiss(props.reportId, dismissReason.value, note.value.trim());
  saving.value = false;
  if (failure.value) return;
  open.value = false;
  pushAlert(t('admin.queues.dismiss.done'), { status: 'success' });
  emit('done');
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-lg">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.queues.dismiss.title') }}</DialogTitle>
        <DialogDescription>{{ $t('admin.queues.dismiss.intro') }}</DialogDescription>
      </DialogHeader>

      <div class="grid gap-2">
        <Label for="admin-dismiss-reason">{{ $t('admin.queues.dismiss.reason') }}</Label>
        <Select v-model="dismissReason">
          <SelectTrigger id="admin-dismiss-reason" class="w-full"><SelectValue /></SelectTrigger>
          <SelectContent>
            <SelectItem v-for="value in Object.values(DismissReason)" :key="value" :value="value">
              {{ $t(`admin.queues.dismiss.reasons.${value}`) }}
            </SelectItem>
          </SelectContent>
        </Select>
        <p v-if="dismissReason === DismissReason.NOT_A_VIOLATION" class="text-xs text-muted-foreground">
          {{ $t('admin.queues.dismiss.lowersTrust') }}
        </p>
      </div>

      <div class="grid gap-2">
        <div class="flex items-baseline justify-between">
          <Label for="admin-dismiss-note">{{ $t('admin.actions.note') }}</Label>
          <span class="text-xs text-muted-foreground">{{ noteLength }} / {{ SANCTION_RULES.noteMax }}</span>
        </div>
        <Textarea id="admin-dismiss-note" v-model="note" rows="4" :maxlength="SANCTION_RULES.noteMax" />
        <p class="text-xs text-muted-foreground">
          {{ $t('admin.actions.noteHint', { min: SANCTION_RULES.noteMin }) }}
        </p>
      </div>

      <SharedFormError v-if="failure" :message="errorMessage(failure)" />

      <DialogFooter class="gap-2">
        <Button variant="outline" :disabled="saving" @click="open = false">{{
          $t('admin.actions.cancel')
        }}</Button>
        <Button :disabled="saving || noteLength < SANCTION_RULES.noteMin" @click="submit">{{
          $t('admin.queues.dismiss.confirm')
        }}</Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

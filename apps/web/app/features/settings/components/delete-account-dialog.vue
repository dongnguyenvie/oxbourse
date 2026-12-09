<script setup lang="ts">
import { DELETE_ACCOUNT_REASON_MAX } from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { AccountSettingsState } from '../composables/use-account-settings';
import { computed, ref, watch } from 'vue';
import { navigateTo, useI18n } from '#imports';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import { Checkbox } from '~/shared/ui/checkbox';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '~/shared/ui/dialog';
import { Label } from '~/shared/ui/label';
import { Textarea } from '~/shared/ui/textarea';

/**
 * ACC-60 / ACC-104: confirm screen with an optional reason (≤ 500), the
 * 30-day restore window and the store-subscription note. On success the
 * browser is signed out and the member lands on the home page.
 */
const props = defineProps<{ state: AccountSettingsState }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const fmt = useFormat();
const settingsError = useErrorMessage('settings');
const reason = ref('');
const acknowledged = ref(false);
const message = computed(() => settingsError(props.state.failure.value));

watch(open, (isOpen) => {
  if (isOpen) {
    reason.value = '';
    acknowledged.value = false;
  }
});

async function confirmDelete() {
  const { data: purgeAt } = await props.state.deleteAccount(reason.value);
  if (!purgeAt) return;
  open.value = false;
  const date = fmt.date(purgeAt, 'long');
  pushAlert(t('settings.delete.done', { date }), { status: 'info', timeout: 10_000 });
  await navigateTo('/', { replace: true });
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('settings.delete.confirmTitle') }}</DialogTitle>
        <DialogDescription>{{ $t('settings.delete.confirmBody') }}</DialogDescription>
      </DialogHeader>

      <ul class="list-disc space-y-1 pl-5 text-sm text-muted-foreground">
        <li>{{ $t('settings.delete.restoreNote') }}</li>
        <li>{{ $t('settings.delete.subscriptionNote') }}</li>
      </ul>

      <div class="flex flex-col gap-2">
        <div class="flex items-baseline justify-between">
          <Label for="settings-delete-reason">{{ $t('settings.delete.reason') }}</Label>
          <span class="text-xs text-muted-foreground"
            >{{ [...reason].length }} / {{ DELETE_ACCOUNT_REASON_MAX }}</span
          >
        </div>
        <Textarea
          id="settings-delete-reason"
          v-model="reason"
          rows="3"
          :maxlength="DELETE_ACCOUNT_REASON_MAX"
          :placeholder="$t('settings.delete.reasonPlaceholder')"
        />
      </div>

      <label class="flex items-start gap-2 text-sm">
        <Checkbox v-model="acknowledged" class="mt-0.5" />
        <span>{{ $t('settings.delete.acknowledge') }}</span>
      </label>

      <SharedFormError :message="message" />

      <DialogFooter class="gap-2">
        <Button variant="outline" class="rounded-full" @click="open = false">{{
          $t('settings.delete.cancel')
        }}</Button>
        <Button
          variant="destructive"
          class="rounded-full"
          :disabled="!acknowledged || state.deleting.value"
          @click="confirmDelete"
        >
          {{ $t('settings.delete.confirm') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

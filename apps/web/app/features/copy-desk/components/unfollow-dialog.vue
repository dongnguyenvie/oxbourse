<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { CopyWalletView } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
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

/**
 * XUI-20: unfollow (`unfollowLeadTrader`, CPY-14, CPY-18): positions close at market or stay as the
 * member's own; any profit share due is settled first.
 */
const props = defineProps<{ wallet: CopyWalletView; unfollow: (closePositions: boolean) => Promise<void> }>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const copyError = useErrorMessage('copyDesk');
const closePositions = ref(true);
const failure = ref<ApiFailure | null>(null);
const saving = ref(false);
const message = computed(() => copyError(failure.value));

watch(open, (isOpen) => {
  if (!isOpen) return;
  closePositions.value = true;
  failure.value = null;
});

async function submit() {
  saving.value = true;
  failure.value = null;
  try {
    await props.unfollow(closePositions.value);
    open.value = false;
    pushAlert(t('copyDesk.unfollow.done', { nickname: props.wallet.portfolioNickname }), {
      status: 'success',
    });
  } catch (e) {
    failure.value = errorFailure(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('copyDesk.unfollow.title', { nickname: wallet.portfolioNickname }) }}</DialogTitle>
        <DialogDescription>{{ $t('copyDesk.unfollow.description') }}</DialogDescription>
      </DialogHeader>
      <form class="flex flex-col gap-4" @submit.prevent="submit">
        <label class="flex items-start gap-2 text-sm">
          <input v-model="closePositions" type="radio" name="unfollow" :value="true" class="mt-1" />
          <span>{{ $t('copyDesk.unfollow.close') }}</span>
        </label>
        <label class="flex items-start gap-2 text-sm">
          <input v-model="closePositions" type="radio" name="unfollow" :value="false" class="mt-1" />
          <span>{{ $t('copyDesk.unfollow.keep') }}</span>
        </label>
        <SharedFormError :message="message" />
        <DialogFooter>
          <Button type="button" variant="outline" @click="open = false">{{ $t('copyDesk.cancel') }}</Button>
          <Button type="submit" variant="destructive" :disabled="saving">{{
            $t('copyDesk.unfollow.submit')
          }}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>

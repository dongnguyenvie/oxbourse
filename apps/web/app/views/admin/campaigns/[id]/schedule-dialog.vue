<script setup lang="ts">
import type { CampaignSegment } from '@repo/core';
import { ref } from 'vue';
import SharedSpinner from '~/shared/components/spinner.vue';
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

/** Schedule (MKT-11): now, or a local date-time up to 30 days ahead; emits the chosen moment. */
defineProps<{ audience: number | null; segment: CampaignSegment; busy: boolean }>();
const open = defineModel<boolean>('open', { required: true });
const emit = defineEmits<{ confirm: [at: Date] }>();

const sendNow = ref(true);
const scheduleAt = ref('');

function confirm() {
  const at = sendNow.value ? new Date() : new Date(scheduleAt.value);
  if (Number.isNaN(at.getTime())) return;
  emit('confirm', at);
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.campaigns.scheduleTitle') }}</DialogTitle>
        <DialogDescription>
          {{
            $t('admin.campaigns.scheduleIntro', {
              count: audience ?? 0,
              segment: $t(`admin.campaigns.segments.${segment}`),
            })
          }}
        </DialogDescription>
      </DialogHeader>
      <div class="space-y-3">
        <label class="flex items-center gap-2 text-sm">
          <input v-model="sendNow" type="radio" :value="true" />{{ $t('admin.campaigns.sendNow') }}
        </label>
        <label class="flex items-center gap-2 text-sm">
          <input v-model="sendNow" type="radio" :value="false" />{{ $t('admin.campaigns.sendLater') }}
        </label>
        <Input
          v-if="!sendNow"
          v-model="scheduleAt"
          type="datetime-local"
          :aria-label="$t('admin.campaigns.sendLater')"
        />
        <p class="text-xs text-muted-foreground">{{ $t('admin.campaigns.scheduleHint') }}</p>
      </div>
      <DialogFooter>
        <Button variant="outline" :disabled="busy" @click="open = false">{{
          $t('admin.actions.cancel')
        }}</Button>
        <Button :disabled="busy || (!sendNow && !scheduleAt)" @click="confirm">
          <SharedSpinner v-if="busy" />
          {{ $t('admin.campaigns.confirmSchedule') }}
        </Button>
      </DialogFooter>
    </DialogContent>
  </Dialog>
</template>

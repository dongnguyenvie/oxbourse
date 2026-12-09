<script setup lang="ts">
import { REASON_MAX, STAFF_CAP_MAX } from '~/features/admin-copy-trading';
import { useAdminErrorMessage } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { computed, ref, watch } from 'vue';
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
import { Textarea } from '~/shared/ui/textarea';

/**
 * One staff decision with the reason the lead trader sees (CPY-50). `cap` (a number) adds the staff cap
 * field; `reasonOptional` lets an approval go without a note.
 */
const props = defineProps<{
  title: string;
  hint: string;
  confirmLabel: string;
  destructive?: boolean;
  reasonOptional?: boolean;
  cap?: number | null;
  submit: (reason: string, cap: number | null) => Promise<ApiFailure | null>;
}>();
const open = defineModel<boolean>('open', { required: true });

const errorMessage = useAdminErrorMessage();
const reason = ref('');
const capText = ref('');
const busy = ref(false);
const failure = ref<ApiFailure | null>(null);

watch(open, (value) => {
  if (!value) return;
  reason.value = '';
  capText.value = props.cap != null ? String(props.cap) : '';
  failure.value = null;
});

const capValue = computed(() => (props.cap != null ? Number(capText.value) : null));
const valid = computed(() => {
  const text = reason.value.trim();
  if (text.length > REASON_MAX || (!props.reasonOptional && text === '')) return false;
  if (capValue.value === null) return true;
  return Number.isInteger(capValue.value) && capValue.value >= 1 && capValue.value <= STAFF_CAP_MAX;
});

async function send() {
  busy.value = true;
  failure.value = await props.submit(reason.value, capValue.value);
  busy.value = false;
  if (!failure.value) open.value = false;
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ title }}</DialogTitle>
        <DialogDescription>{{ hint }}</DialogDescription>
      </DialogHeader>
      <form class="grid gap-3" @submit.prevent="send">
        <div v-if="cap != null" class="grid gap-1">
          <Label for="copy-cap" class="text-xs text-muted-foreground">{{
            $t('admin.copyTrading.fields.cap', { max: STAFF_CAP_MAX })
          }}</Label>
          <Input
            id="copy-cap"
            v-model="capText"
            type="number"
            min="1"
            :max="STAFF_CAP_MAX"
            class="font-mono"
          />
        </div>
        <div class="grid gap-1">
          <Label for="copy-reason" class="text-xs text-muted-foreground">{{
            reasonOptional
              ? $t('admin.copyTrading.fields.reasonOptional')
              : $t('admin.copyTrading.fields.reason')
          }}</Label>
          <Textarea id="copy-reason" v-model="reason" rows="3" :maxlength="REASON_MAX" />
        </div>
        <p v-if="failure" class="text-sm text-destructive">{{ errorMessage(failure) }}</p>
        <DialogFooter class="gap-2">
          <Button type="button" variant="outline" :disabled="busy" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button
            type="submit"
            :variant="destructive ? 'destructive' : 'default'"
            :disabled="busy || !valid"
            >{{ confirmLabel }}</Button
          >
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>

<script setup lang="ts">
import { SANCTION_REASONS, SANCTION_RULES, useAdminErrorMessage } from '~/features/admin';
import { BAN_ENTRY_KINDS, emptyBanEntryForm } from '~/features/admin-ban-list';
import type { ApiFailure } from '~/core/api/api-errors';
import { computed, reactive, watch } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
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
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Textarea } from '~/shared/ui/textarea';

const open = defineModel<boolean>('open', { required: true });
defineProps<{ saving: boolean; failure: ApiFailure | null }>();
const emit = defineEmits<{ submit: [form: ReturnType<typeof emptyBanEntryForm>] }>();
const errorMessage = useAdminErrorMessage();

const form = reactive(emptyBanEntryForm());
watch(open, (value) => {
  if (value) Object.assign(form, emptyBanEntryForm());
});
const valid = computed(
  () =>
    form.value.trim().length >= 3 && form.reason !== '' && form.note.trim().length >= SANCTION_RULES.noteMin,
);

function submit() {
  if (valid.value) emit('submit', { ...form });
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-lg">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.banList.add') }}</DialogTitle>
        <DialogDescription>{{ $t('admin.banList.addHint') }}</DialogDescription>
      </DialogHeader>
      <form class="space-y-4" @submit.prevent="submit">
        <div class="space-y-1.5">
          <Label for="ban-kind">{{ $t('admin.banList.columns.kind') }}</Label>
          <Select v-model="form.kind">
            <SelectTrigger id="ban-kind" class="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="kind in BAN_ENTRY_KINDS" :key="kind" :value="kind">{{
                $t(`admin.banList.kinds.${kind}`)
              }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="space-y-1.5">
          <Label for="ban-value">{{ $t('admin.banList.value') }}</Label>
          <Input
            id="ban-value"
            v-model="form.value"
            required
            minlength="3"
            maxlength="320"
            autocomplete="off"
            :placeholder="$t(`admin.banList.valuePlaceholder.${form.kind}`)"
          />
        </div>
        <div class="space-y-1.5">
          <Label for="ban-reason">{{ $t('admin.actions.reason') }}</Label>
          <Select v-model="form.reason">
            <SelectTrigger id="ban-reason" class="w-full">
              <SelectValue :placeholder="$t('admin.actions.reasonPlaceholder')" />
            </SelectTrigger>
            <SelectContent>
              <SelectItem v-for="key in SANCTION_REASONS" :key="key" :value="key">{{
                $t(`admin.reasons.${key}`)
              }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="space-y-1.5">
          <Label for="ban-note">{{ $t('admin.actions.note') }}</Label>
          <Textarea id="ban-note" v-model="form.note" rows="3" :maxlength="SANCTION_RULES.noteMax" />
          <p class="text-xs text-muted-foreground">
            {{ $t('admin.banList.noteHint', { min: SANCTION_RULES.noteMin }) }}
          </p>
        </div>
        <SharedFormError v-if="failure" :message="errorMessage(failure)" />
        <DialogFooter class="gap-2">
          <Button type="button" variant="ghost" :disabled="saving" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button type="submit" :disabled="saving || !valid">
            <SharedSpinner v-if="saving" />
            {{ $t('admin.banList.addConfirm') }}
          </Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>

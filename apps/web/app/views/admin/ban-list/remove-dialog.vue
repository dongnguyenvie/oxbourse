<script setup lang="ts">
import { SANCTION_RULES, useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import type { BanEntryRow } from '~/features/admin-ban-list';
import type { ApiFailure } from '~/core/api/api-errors';
import { computed, ref, watch } from 'vue';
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
import { Label } from '~/shared/ui/label';
import { Textarea } from '~/shared/ui/textarea';

const open = defineModel<boolean>('open', { required: true });
const props = defineProps<{ row: BanEntryRow | null; saving: boolean; failure: ApiFailure | null }>();
const emit = defineEmits<{ submit: [note: string] }>();
const errorMessage = useAdminErrorMessage();
const { formatEnum } = useAdminFormat();

const removeNote = ref('');
watch(open, (value) => {
  if (value) removeNote.value = '';
});
const removeValid = computed(() => removeNote.value.trim().length >= SANCTION_RULES.noteMin);

function submitRemove() {
  if (props.row && removeValid.value) emit('submit', removeNote.value);
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md">
      <DialogHeader>
        <DialogTitle>{{ $t('admin.banList.removeTitle') }}</DialogTitle>
        <DialogDescription>
          {{
            $t('admin.banList.removeBody', {
              kind: formatEnum('admin.banList.kinds', row?.kind),
              hash: row?.hashPrefix ?? '',
            })
          }}
        </DialogDescription>
      </DialogHeader>
      <form class="space-y-4" @submit.prevent="submitRemove">
        <div class="space-y-1.5">
          <Label for="ban-remove-note">{{ $t('admin.actions.note') }}</Label>
          <Textarea id="ban-remove-note" v-model="removeNote" rows="3" :maxlength="SANCTION_RULES.noteMax" />
          <p class="text-xs text-muted-foreground">
            {{ $t('admin.banList.noteHint', { min: SANCTION_RULES.noteMin }) }}
          </p>
        </div>
        <SharedFormError v-if="failure" :message="errorMessage(failure)" />
        <DialogFooter class="gap-2">
          <Button type="button" variant="outline" :disabled="saving" @click="open = false">{{
            $t('admin.actions.cancel')
          }}</Button>
          <Button type="submit" variant="destructive" :disabled="saving || !removeValid">
            <SharedSpinner v-if="saving" />
            {{ $t('admin.banList.removeConfirm') }}
          </Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>

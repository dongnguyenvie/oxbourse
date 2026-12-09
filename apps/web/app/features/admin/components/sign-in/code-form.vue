<script setup lang="ts">
import { computed, ref } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';

/**
 * One code field for both TOTP steps: a 6-digit authenticator code, or (when
 * `allowRecovery`) one of the recovery codes (ACC-82).
 */
const props = defineProps<{
  busy: boolean;
  error: string | null;
  allowRecovery?: boolean;
  submitLabel: string;
}>();
const emit = defineEmits<{ submit: [code: string]; back: [] }>();

const code = ref('');
const normalized = computed(() => code.value.replace(/\s+/g, ''));
const canSubmit = computed(() =>
  props.allowRecovery ? normalized.value.length >= 6 : /^\d{6}$/.test(normalized.value),
);

function submit() {
  if (canSubmit.value) emit('submit', normalized.value);
}
</script>

<template>
  <form class="space-y-4" @submit.prevent="submit">
    <div class="space-y-1.5">
      <Label for="admin-code">{{ $t('admin.signIn.code') }}</Label>
      <Input
        id="admin-code"
        v-model="code"
        autocomplete="one-time-code"
        :inputmode="allowRecovery ? 'text' : 'numeric'"
        :maxlength="allowRecovery ? 32 : 6"
        class="font-mono tracking-widest"
        required
        :disabled="busy"
      />
      <p v-if="allowRecovery" class="text-xs text-muted-foreground">{{ $t('admin.signIn.recoveryHint') }}</p>
    </div>
    <SharedFormError :message="error" />
    <div class="flex gap-2">
      <Button type="button" variant="outline" :disabled="busy" @click="emit('back')">{{
        $t('admin.signIn.back')
      }}</Button>
      <Button type="submit" class="flex-1" :disabled="busy || !canSubmit">{{ submitLabel }}</Button>
    </div>
  </form>
</template>

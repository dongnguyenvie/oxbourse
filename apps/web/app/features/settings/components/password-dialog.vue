<script setup lang="ts">
import { ErrorCode, MEMBER_PASSWORD_MIN_LENGTH } from '@repo/core';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { passwordFits } from '~/features/auth';
import type { usePasswordSettings } from '../composables/use-password-settings';
import { computed, ref, watch } from 'vue';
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

/**
 * WEB-76: "Set password" (ACC-201) or "Change password" (ACC-202, the current one re-entered; the
 * member's other sessions end).
 */
const props = defineProps<{ state: ReturnType<typeof usePasswordSettings> }>();
const emit = defineEmits<{ saved: [] }>();
const open = defineModel<boolean>('open', { required: true });

const settingsError = useErrorMessage('settings');
const current = ref('');
const next = ref('');
const failure = ref<ApiFailure | null>(null);
const message = computed(() => settingsError(failure.value));
const changing = computed(() => props.state.hasPassword.value === true);

watch(open, (isOpen) => {
  if (!isOpen) return;
  current.value = '';
  next.value = '';
  failure.value = null;
});

async function submit() {
  if (!passwordFits(next.value)) {
    failure.value = apiFailure(ErrorCode.WEAK_PASSWORD);
    return;
  }
  failure.value = changing.value
    ? await props.state.change(current.value, next.value)
    : await props.state.set(next.value);
  if (failure.value) return;
  open.value = false;
  emit('saved');
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-md rounded-xl">
      <DialogHeader>
        <DialogTitle>{{
          changing ? $t('settings.password.changeTitle') : $t('settings.password.setTitle')
        }}</DialogTitle>
        <DialogDescription>
          {{ changing ? $t('settings.password.changeBody') : $t('settings.password.setBody') }}
        </DialogDescription>
      </DialogHeader>
      <form class="flex flex-col gap-2" novalidate @submit.prevent="submit">
        <template v-if="changing">
          <Label for="settings-password-current">{{ $t('settings.password.current') }}</Label>
          <Input
            id="settings-password-current"
            v-model="current"
            type="password"
            autocomplete="current-password"
          />
        </template>
        <Label for="settings-password-new" :class="changing ? 'mt-2' : ''">{{
          $t('settings.password.new')
        }}</Label>
        <Input
          id="settings-password-new"
          v-model="next"
          type="password"
          autocomplete="new-password"
          :aria-invalid="!!message"
        />
        <p class="text-13 text-muted-foreground">
          {{ $t('auth.password.hint', { min: MEMBER_PASSWORD_MIN_LENGTH }) }}
        </p>
        <SharedFormError :message="message" />
        <DialogFooter class="mt-2 gap-2">
          <Button type="button" variant="outline" class="rounded-full" @click="open = false">
            {{ $t('settings.password.cancel') }}
          </Button>
          <Button type="submit" class="rounded-full" :disabled="state.busy.value">
            {{ $t('settings.password.save') }}
          </Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>
</template>

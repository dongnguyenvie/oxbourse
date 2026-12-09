<script setup lang="ts">
import { APPEAL_MESSAGE, ErrorCode } from '@repo/core';
import { useBanAppeal } from '~/features/auth';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { ref } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Label } from '~/shared/ui/label';
import { Textarea } from '~/shared/ui/textarea';

const props = defineProps<{ appealToken: string }>();
const emit = defineEmits<{ sent: [] }>();

const appeal = useBanAppeal();
const message = ref('');
const failure = ref<ApiFailure | null>(null);
const errorMessage = useErrorMessage('auth.appeal');

async function send() {
  if (appeal.pending.value) return;
  failure.value = null;
  if (message.value.trim().length < APPEAL_MESSAGE.min) {
    failure.value = apiFailure(ErrorCode.MESSAGE_LENGTH);
    return;
  }
  failure.value = await appeal.submit(props.appealToken, message.value.trim());
  if (!failure.value) emit('sent');
}
</script>

<template>
  <form class="flex flex-col gap-2" novalidate @submit.prevent="send">
    <Label for="appeal-message" class="font-semibold">{{ $t('auth.appeal.formTitle') }}</Label>
    <p class="text-sm text-muted-foreground">{{ $t('auth.appeal.hint') }}</p>
    <Textarea
      id="appeal-message"
      v-model="message"
      rows="6"
      :maxlength="APPEAL_MESSAGE.max"
      :placeholder="$t('auth.appeal.placeholder', { min: APPEAL_MESSAGE.min })"
      :aria-invalid="!!failure"
    />
    <span class="self-end text-xs text-muted-foreground"
      >{{ message.length }} / {{ APPEAL_MESSAGE.max }}</span
    >
    <SharedFormError v-if="failure" :message="errorMessage(failure, { min: APPEAL_MESSAGE.min })" />
    <Button type="submit" variant="primary" size="lg" :disabled="appeal.pending.value">
      {{ appeal.pending.value ? $t('auth.appeal.sending') : $t('auth.appeal.submit') }}
    </Button>
  </form>
</template>

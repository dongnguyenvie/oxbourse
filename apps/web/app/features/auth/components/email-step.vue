<script setup lang="ts">
import { EMAIL_MAX_LENGTH, ErrorCode } from '@repo/core';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import type { EmailChallenge } from '../auth-types';
import { useAuthFailureMessage } from '../composables/use-auth-failure-message';
import { useOtpRequest } from '../composables/use-otp-request';
import { onMounted, ref, useTemplateRef } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';

const props = defineProps<{ initialEmail?: string }>();
const emit = defineEmits<{ sent: [challenge: EmailChallenge] }>();

/** Same bounds as the API (ACC-1); the API stays the judge of RFC 5322. */
const EMAIL_PATTERN = /^[^\s@]+@[^\s@]+\.[^\s@]+$/;

const email = ref(props.initialEmail ?? '');
const failure = ref<ApiFailure | null>(null);
const message = useAuthFailureMessage(failure);
const { pending, requestEmail } = useOtpRequest();

/** The email field takes focus on arrival, so the member can type at once. */
const field = useTemplateRef<HTMLFormElement>('form');
onMounted(() => field.value?.querySelector<HTMLInputElement>('input')?.focus());

async function submit() {
  const value = email.value.trim().toLowerCase();
  if (!EMAIL_PATTERN.test(value) || value.length > EMAIL_MAX_LENGTH) {
    failure.value = apiFailure(ErrorCode.INVALID_EMAIL);
    return;
  }
  failure.value = null;
  const sent = await requestEmail(value);
  if (sent.failure) {
    failure.value = sent.failure;
    return;
  }
  emit('sent', sent.data);
}
</script>

<template>
  <form ref="form" class="flex flex-col" novalidate @submit.prevent="submit">
    <Label for="sign-in-email" class="mb-2 text-13 font-semibold">{{ $t('auth.email.label') }}</Label>
    <Input
      id="sign-in-email"
      v-model="email"
      type="email"
      inputmode="email"
      autocomplete="email"
      :placeholder="$t('auth.email.placeholder')"
      :aria-invalid="!!message"
      aria-describedby="sign-in-email-error"
    />
    <SharedFormError id="sign-in-email-error" class="mt-2" :message="message" />
    <Button type="submit" variant="primary" size="lg" class="mt-3.5 w-full" :disabled="pending">
      {{ pending ? $t('auth.email.sending') : $t('auth.email.submit') }}
    </Button>
  </form>
</template>

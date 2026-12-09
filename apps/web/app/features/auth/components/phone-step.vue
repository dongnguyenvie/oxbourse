<script setup lang="ts">
import { ErrorCode } from '@repo/core';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import type { PhoneChallenge } from '../auth-types';
import { useAuthFailureMessage } from '../composables/use-auth-failure-message';
import { useOtpRequest } from '../composables/use-otp-request';
import { ref } from 'vue';
import AuthPhoneField from './phone-field.vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Label } from '~/shared/ui/label';

const emit = defineEmits<{ sent: [challenge: PhoneChallenge] }>();

const phone = ref('');
const country = ref('');
const failure = ref<ApiFailure | null>(null);
const message = useAuthFailureMessage(failure);
const { pending, requestPhone } = useOtpRequest();

async function submit() {
  const typed = phone.value.trim();
  const value = (typed.startsWith('+') ? '+' : '') + typed.replace(/\D/g, '');
  if (value.replace(/\D/g, '').length < 6) {
    failure.value = apiFailure(ErrorCode.INVALID_PHONE);
    return;
  }
  failure.value = null;
  const sent = await requestPhone(value, country.value);
  if (sent.failure) {
    failure.value = sent.failure;
    return;
  }
  emit('sent', sent.data);
}
</script>

<template>
  <form class="flex flex-col" novalidate @submit.prevent="submit">
    <Label for="sign-in-phone" class="mb-2 text-13 font-bold">{{ $t('auth.phone.label') }}</Label>
    <AuthPhoneField
      id="sign-in-phone"
      v-model:phone="phone"
      v-model:country="country"
      :invalid="!!message"
      describedby="sign-in-phone-error"
    />
    <SharedFormError id="sign-in-phone-error" class="mt-2" :message="message" />
    <Button type="submit" variant="primary" size="lg" class="mt-3.5 w-full" :disabled="pending">
      {{ pending ? $t('auth.phone.sending') : $t('auth.phone.submit') }}
    </Button>
  </form>
</template>

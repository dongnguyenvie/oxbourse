<script setup lang="ts">
import { ErrorCode, OTP } from '@repo/core';
import { useAuthFailureMessage } from '../composables/use-auth-failure-message';
import { useMemberSignIn } from '../composables/use-member-sign-in';
import { useOtpRequest } from '../composables/use-otp-request';
import type { CodeChallenge } from '../auth-types';
import { computed, nextTick, onMounted, ref, useTemplateRef } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { useCountdown } from '~/shared/composables/use-countdown';
import { Button } from '~/shared/ui/button';
import { PinInput, PinInputGroup, PinInputSlot } from '~/shared/ui/pin-input';

const CODE_LENGTH = OTP.codeLength;
/** After these the challenge is dead; only a new code helps (ACC-4, ACC-6). */
const DEAD_CHALLENGE: string[] = [ErrorCode.OTP_LOCKED, ErrorCode.OTP_EXPIRED];

const props = defineProps<{ challenge: CodeChallenge }>();
const emit = defineEmits<{ back: []; resent: [challenge: CodeChallenge] }>();

const digits = ref<number[]>([]);
const { run, pending, failure } = useMemberSignIn();
const message = useAuthFailureMessage(failure);
const { pending: resending, requestEmail } = useOtpRequest();
const countdown = useCountdown(() => props.challenge.resendAvailableAt);
const challengeDead = computed(() => !!failure.value && DEAD_CHALLENGE.includes(failure.value.code));
const form = useTemplateRef<HTMLFormElement>('form');

/** QA-11: the first slot takes focus so the member can type or paste the code right away. */
function focusFirstSlot() {
  nextTick(() => form.value?.querySelector<HTMLInputElement>('input')?.focus());
}
onMounted(focusFirstSlot);

async function submit(value: (number | undefined)[] = digits.value) {
  const code = value.join('');
  if (code.length !== CODE_LENGTH || pending.value || challengeDead.value) return;
  const failed = await run('emailOtp', {
    challengeId: props.challenge.challengeId,
    code,
  });
  if (failed) {
    digits.value = [];
    focusFirstSlot();
  }
}

async function requestNewCode() {
  const email = 'email' in props.challenge ? props.challenge.email : '';
  const sent = await requestEmail(email);
  if (sent.failure) {
    failure.value = sent.failure;
    return;
  }
  failure.value = null;
  digits.value = [];
  focusFirstSlot();
  emit('resent', sent.data);
}
</script>

<template>
  <form ref="form" class="flex flex-col gap-4" @submit.prevent="submit()">
    <p class="-mt-3 text-15 text-muted-foreground">
      <i18n-t keypath="auth.code.sentTo" tag="span">
        <template #email>
          <span class="font-semibold text-foreground">{{ 'email' in challenge ? challenge.email : '' }}</span>
        </template>
      </i18n-t>
    </p>

    <PinInput
      id="sign-in-code"
      v-model="digits"
      otp
      type="number"
      :disabled="pending || challengeDead"
      :aria-label="$t('auth.code.label')"
      @complete="submit"
    >
      <PinInputGroup>
        <PinInputSlot
          v-for="(_, index) in CODE_LENGTH"
          :key="index"
          :index="index"
          :aria-invalid="!!message"
          autocomplete="one-time-code"
        />
      </PinInputGroup>
    </PinInput>

    <p class="-mt-1 text-13 text-muted-foreground">{{ $t('auth.code.pasteHint') }}</p>

    <SharedFormError :message="message" />

    <Button
      type="submit"
      variant="primary"
      size="lg"
      class="w-full"
      :disabled="pending || challengeDead || digits.join('').length !== CODE_LENGTH"
    >
      {{ pending ? $t('auth.code.verifying') : $t('auth.code.submit') }}
    </Button>

    <div class="flex w-full items-center justify-between text-sm">
      <Button type="button" variant="link" class="h-auto px-0 font-semibold" @click="emit('back')">{{
        $t('auth.code.changeEmail')
      }}</Button>
      <Button
        type="button"
        variant="link"
        class="num h-auto px-0 font-semibold disabled:text-muted-foreground disabled:opacity-100"
        :disabled="countdown.running.value || resending"
        @click="requestNewCode"
      >
        {{
          !countdown.running.value
            ? $t('auth.code.resend')
            : $t('auth.code.resendIn', { time: countdown.label.value })
        }}
      </Button>
    </div>
  </form>
</template>

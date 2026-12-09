<script setup lang="ts">
import { ErrorCode, OTP } from '@repo/core';
import { useAuthFailureMessage } from '../composables/use-auth-failure-message';
import { useMemberSignIn } from '../composables/use-member-sign-in';
import { useOtpRequest } from '../composables/use-otp-request';
import { useSmsDemoInbox } from '../composables/use-sms-demo-inbox';
import type { CodeChallenge, PhoneChallenge } from '../auth-types';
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
const { pending: resending, requestEmail, requestPhone } = useOtpRequest();
const phoneChallenge = computed<PhoneChallenge | null>(() =>
  'phone' in props.challenge ? props.challenge : null,
);
const smsDemoInbox = useSmsDemoInbox();
/** ACC-160: on a demo the SMS lands in the demo inbox (ACC-155); null elsewhere. */
const demoInbox = computed(() =>
  phoneChallenge.value && smsDemoInbox ? smsDemoInbox(phoneChallenge.value.e164) : null,
);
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
  const failed = await run(phoneChallenge.value ? 'phoneOtp' : 'emailOtp', {
    challengeId: props.challenge.challengeId,
    code,
  });
  if (failed) {
    digits.value = [];
    focusFirstSlot();
  }
}

async function requestNewCode() {
  const sms = phoneChallenge.value;
  const email = 'email' in props.challenge ? props.challenge.email : '';
  const sent = sms ? await requestPhone(sms.phone, sms.country) : await requestEmail(email);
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
  <form ref="form" class="flex flex-col items-center gap-4" @submit.prevent="submit()">
    <p class="-mt-3 text-center text-15 text-soft-foreground">
      <i18n-t :keypath="phoneChallenge ? 'auth.code.sentToPhone' : 'auth.code.sentTo'" tag="span">
        <template #email>
          <span class="font-semibold text-foreground">{{ 'email' in challenge ? challenge.email : '' }}</span>
        </template>
        <template #phone>
          <span class="font-semibold text-foreground">{{ phoneChallenge?.phone }}</span>
        </template>
      </i18n-t>
    </p>

    <i18n-t
      v-if="demoInbox"
      keypath="auth.code.demoInbox"
      tag="p"
      class="-mt-2 text-center text-sm text-soft-foreground"
    >
      <template #address>
        <a :href="demoInbox.url" target="_blank" rel="noopener" class="font-semibold text-brand underline">{{
          demoInbox.address
        }}</a>
      </template>
    </i18n-t>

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

    <SharedFormError center :message="message" />

    <Button
      type="submit"
      variant="primary"
      size="lg"
      class="mt-2 w-full"
      :disabled="pending || challengeDead || digits.join('').length !== CODE_LENGTH"
    >
      {{ pending ? $t('auth.code.verifying') : $t('auth.code.submit') }}
    </Button>

    <div class="flex w-full items-center justify-between text-sm">
      <Button type="button" variant="link" class="h-auto px-0 font-bold" @click="emit('back')">{{
        phoneChallenge ? $t('auth.code.changePhone') : $t('auth.code.changeEmail')
      }}</Button>
      <Button
        type="button"
        variant="link"
        class="h-auto px-0 font-bold disabled:text-muted-foreground disabled:opacity-100"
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

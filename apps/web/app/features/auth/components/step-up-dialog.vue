<script setup lang="ts">
import { ErrorCode, OTP } from '@repo/core';
import type { ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { useAuthMethods } from '../composables/use-auth-methods';
import { useStepUp } from '../composables/use-step-up';
import { computed, ref, watch } from 'vue';
import SharedFormError from '~/shared/components/form-error.vue';
import { useCountdown } from '~/shared/composables/use-countdown';
import { Button } from '~/shared/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '~/shared/ui/dialog';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { PinInput, PinInputGroup, PinInputSlot } from '~/shared/ui/pin-input';

/**
 * SEC-9: asks for the email code that confirms a security action. It opens when a call
 * wrapped by `useStepUp().withStepUp` is refused with `STEP_UP_REQUIRED`, mails the code to
 * the member's own address, and on a verified code the waiting call runs again. Mount once
 * on a page whose actions need it. With emailed codes off (ACC-197) it asks for the password
 * instead (ACC-202) and mails nothing.
 */
const CODE_LENGTH = OTP.codeLength;
/** After these the challenge is dead; only a new code helps (ACC-4, ACC-6). */
const DEAD_CHALLENGE: string[] = [ErrorCode.OTP_LOCKED, ErrorCode.OTP_EXPIRED];

const { open, pending, requestCode, verifyCode, verifyPassword, cancel } = useStepUp();
const methods = useAuthMethods();
const byPassword = computed(() => !methods.emailCode.value);
const password = ref('');
const settingsError = useErrorMessage('settings');
const challengeId = ref<string | null>(null);
const resendAt = ref<string | null>(null);
const digits = ref<number[]>([]);
const failure = ref<ApiFailure | null>(null);
const countdown = useCountdown(() => resendAt.value);
const message = computed(() => settingsError(failure.value));
const challengeDead = computed(() => !!failure.value && DEAD_CHALLENGE.includes(failure.value.code));

async function sendCode() {
  failure.value = null;
  digits.value = [];
  const sent = await requestCode();
  if (sent.failure) {
    failure.value = sent.failure;
    return;
  }
  challengeId.value = sent.data.challengeId;
  resendAt.value = sent.data.resendAvailableAt;
}

watch(open, (isOpen) => {
  if (!isOpen) return;
  challengeId.value = null;
  password.value = '';
  failure.value = null;
  if (!byPassword.value) void sendCode();
});

async function submitPassword() {
  if (!password.value || pending.value) return;
  failure.value = await verifyPassword(password.value);
  if (failure.value) password.value = '';
}

async function submit(value: (number | undefined)[] = digits.value) {
  const code = value.join('');
  if (!challengeId.value || code.length !== CODE_LENGTH || pending.value || challengeDead.value) return;
  failure.value = await verifyCode(challengeId.value, code);
  if (failure.value) digits.value = [];
}

function onOpenChange(isOpen: boolean) {
  if (!isOpen) cancel();
}
</script>

<template>
  <Dialog :open="open" @update:open="onOpenChange">
    <DialogContent class="max-w-sm rounded-xl">
      <DialogHeader>
        <DialogTitle>{{ $t('auth.stepUp.title') }}</DialogTitle>
        <DialogDescription>
          {{ byPassword ? $t('auth.stepUp.passwordDescription') : $t('auth.stepUp.description') }}
        </DialogDescription>
      </DialogHeader>

      <form v-if="byPassword" class="flex flex-col gap-3" novalidate @submit.prevent="submitPassword">
        <Label for="step-up-password">{{ $t('auth.password.label') }}</Label>
        <Input
          id="step-up-password"
          v-model="password"
          type="password"
          autocomplete="current-password"
          :aria-invalid="!!message"
        />
        <SharedFormError :message="message" />
        <div class="flex w-full items-center justify-between text-sm">
          <Button type="button" variant="link" class="px-0" @click="cancel">
            {{ $t('auth.stepUp.cancel') }}
          </Button>
        </div>
        <Button type="submit" class="w-full rounded-full" :disabled="pending || !password">
          {{ $t('auth.stepUp.confirm') }}
        </Button>
      </form>

      <form v-else class="flex flex-col items-center gap-3" @submit.prevent="submit()">
        <PinInput
          id="step-up-code"
          v-model="digits"
          otp
          type="number"
          :disabled="pending || !challengeId || challengeDead"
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
        <div class="flex w-full items-center justify-between text-sm">
          <Button type="button" variant="link" class="px-0" @click="cancel">
            {{ $t('auth.stepUp.cancel') }}
          </Button>
          <Button
            type="button"
            variant="link"
            class="px-0"
            :disabled="countdown.running.value || pending"
            @click="sendCode"
          >
            {{
              !countdown.running.value
                ? $t('auth.code.resend')
                : $t('auth.code.resendIn', { time: countdown.label.value })
            }}
          </Button>
        </div>
        <Button
          type="submit"
          class="w-full rounded-full"
          :disabled="pending || !challengeId || digits.join('').length !== CODE_LENGTH"
        >
          {{ $t('auth.stepUp.confirm') }}
        </Button>
      </form>
    </DialogContent>
  </Dialog>
</template>

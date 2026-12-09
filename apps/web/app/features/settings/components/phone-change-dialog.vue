<script setup lang="ts">
import { ErrorCode, OTP } from '@repo/core';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { usePhoneChange } from '../composables/use-phone-change';
import { computed, ref, watch } from 'vue';
import { AuthPhoneField } from '~/features/auth';
import SharedFormError from '~/shared/components/form-error.vue';
import { useCountdown } from '~/shared/composables/use-countdown';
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
import { PinInput, PinInputGroup, PinInputSlot } from '~/shared/ui/pin-input';

/**
 * ACC-156: new number → 6-digit SMS code sent there → `confirmPhoneChange`.
 * Also how a member without a phone adds one.
 */
const props = defineProps<{ hasPhone: boolean }>();
const emit = defineEmits<{ changed: [] }>();
const open = defineModel<boolean>('open', { required: true });

const CODE_LENGTH = OTP.codeLength;
const settingsError = useErrorMessage('settings');
const phone = ref('');
const country = ref('');
const digits = ref<number[]>([]);
const resendAt = ref<string | null>(null);
const step = ref<'phone' | 'code'>('phone');
const failure = ref<ApiFailure | null>(null);

const { busy, requestCode, confirmCode } = usePhoneChange();
const countdown = useCountdown(() => resendAt.value);
const message = computed(() => settingsError(failure.value));

watch(open, (isOpen) => {
  if (!isOpen) return;
  phone.value = '';
  digits.value = [];
  step.value = 'phone';
  failure.value = null;
});

function cleaned() {
  const typed = phone.value.trim();
  return (typed.startsWith('+') ? '+' : '') + typed.replace(/\D/g, '');
}

async function sendCode() {
  const newPhone = cleaned();
  if (newPhone.replace(/\D/g, '').length < 6) {
    failure.value = apiFailure(ErrorCode.INVALID_PHONE);
    return;
  }
  failure.value = null;
  const sent = await requestCode(newPhone, country.value);
  if (sent.failure) {
    failure.value = sent.failure;
    return;
  }
  resendAt.value = sent.data;
  digits.value = [];
  step.value = 'code';
}

async function submitCode(value: (number | undefined)[] = digits.value) {
  const code = value.join('');
  if (code.length !== CODE_LENGTH || busy.value) return;
  failure.value = null;
  failure.value = await confirmCode(code);
  if (failure.value) {
    digits.value = [];
    return;
  }
  open.value = false;
  emit('changed');
}
</script>

<template>
  <Dialog v-model:open="open">
    <DialogContent class="max-w-sm rounded-xl">
      <DialogHeader>
        <DialogTitle>{{
          props.hasPhone ? $t('settings.phone.changeTitle') : $t('settings.phone.addTitle')
        }}</DialogTitle>
        <DialogDescription>
          {{
            step === 'phone'
              ? $t('settings.phone.enterNew')
              : $t('settings.phone.codeSent', { phone: cleaned() })
          }}
        </DialogDescription>
      </DialogHeader>

      <form v-if="step === 'phone'" class="flex flex-col gap-3" novalidate @submit.prevent="sendCode">
        <Label for="settings-new-phone" class="sr-only">{{ $t('settings.phone.newPhone') }}</Label>
        <AuthPhoneField
          id="settings-new-phone"
          v-model:phone="phone"
          v-model:country="country"
          :invalid="!!message"
        />
        <SharedFormError :message="message" />
        <DialogFooter>
          <Button type="submit" class="rounded-full" :disabled="busy || !phone.trim()">
            {{ $t('settings.phone.sendCode') }}
          </Button>
        </DialogFooter>
      </form>

      <form v-else class="flex flex-col items-center gap-3" @submit.prevent="submitCode()">
        <PinInput
          id="settings-phone-code"
          v-model="digits"
          otp
          type="number"
          :disabled="busy"
          :aria-label="$t('auth.code.label')"
          @complete="submitCode"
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
          <Button type="button" variant="link" class="px-0" @click="step = 'phone'">
            {{ $t('settings.phone.back') }}
          </Button>
          <Button
            type="button"
            variant="link"
            class="px-0"
            :disabled="countdown.running.value || busy"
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
          :disabled="busy || digits.join('').length !== CODE_LENGTH"
        >
          {{ $t('settings.phone.confirm') }}
        </Button>
      </form>
    </DialogContent>
  </Dialog>
</template>

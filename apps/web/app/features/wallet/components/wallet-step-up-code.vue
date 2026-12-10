<script setup lang="ts">
import { ref, watch } from 'vue';
import { OTP } from '@repo/core';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { DialogFooter } from '~/shared/ui/dialog';
import { Input } from '~/shared/ui/input';
import { PinInput, PinInputGroup, PinInputSlot } from '~/shared/ui/pin-input';

/**
 * SEC-9: the step-up proof inside a dialog: the six digits of the emailed code, or the member's
 * password when the deployment has codes off (`byPassword`). `submit` carries the code or the
 * password; the field empties whenever an error arrives.
 */
const props = defineProps<{
  busy: boolean;
  message: string | null;
  submitLabel: string;
  byPassword?: boolean;
}>();
const emit = defineEmits<{ submit: [secret: string]; back: [] }>();

const CODE_LENGTH = OTP.codeLength;
const digits = ref<number[]>([]);
const password = ref('');

watch(
  () => props.message,
  (message) => {
    if (message) {
      digits.value = [];
      password.value = '';
    }
  },
);

function send() {
  if (props.byPassword) {
    if (password.value && !props.busy) emit('submit', password.value);
    return;
  }
  const code = digits.value.join('');
  if (code.length !== CODE_LENGTH || props.busy) return;
  emit('submit', code);
}
</script>

<template>
  <form class="flex flex-col items-center gap-4" @submit.prevent="send">
    <Input
      v-if="byPassword"
      v-model="password"
      type="password"
      autocomplete="current-password"
      class="w-full"
      :disabled="busy"
      :aria-invalid="!!message"
      :aria-label="$t('wallet.stepUp.passwordLabel')"
      :placeholder="$t('wallet.stepUp.passwordLabel')"
    />
    <PinInput
      v-else
      v-model="digits"
      otp
      type="number"
      :disabled="busy"
      :aria-label="$t('wallet.withdraw.codeLabel')"
      @complete="send"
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

    <DialogFooter class="w-full">
      <Button type="button" variant="outline" :disabled="busy" @click="$emit('back')">{{
        $t('wallet.withdraw.back')
      }}</Button>
      <Button
        type="submit"
        :disabled="busy || (byPassword ? !password : digits.join('').length !== CODE_LENGTH)"
      >
        {{ submitLabel }}
      </Button>
    </DialogFooter>
  </form>
</template>

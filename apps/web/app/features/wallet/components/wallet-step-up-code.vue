<script setup lang="ts">
import { ref, watch } from 'vue';
import { OTP } from '@repo/core';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { DialogFooter } from '~/shared/ui/dialog';
import { PinInput, PinInputGroup, PinInputSlot } from '~/shared/ui/pin-input';

/**
 * SEC-9: the six digits of the emailed step-up code, inside a dialog. `submit` carries the code;
 * the boxes empty whenever an error arrives.
 */
const props = defineProps<{ busy: boolean; message: string | null; submitLabel: string }>();
const emit = defineEmits<{ submit: [code: string]; back: [] }>();

const CODE_LENGTH = OTP.codeLength;
const digits = ref<number[]>([]);

watch(
  () => props.message,
  (message) => {
    if (message) digits.value = [];
  },
);

function send() {
  const code = digits.value.join('');
  if (code.length !== CODE_LENGTH || props.busy) return;
  emit('submit', code);
}
</script>

<template>
  <form class="flex flex-col items-center gap-4" @submit.prevent="send">
    <PinInput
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
      <Button type="submit" :disabled="busy || digits.join('').length !== CODE_LENGTH">
        {{ submitLabel }}
      </Button>
    </DialogFooter>
  </form>
</template>

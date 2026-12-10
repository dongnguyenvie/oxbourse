<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { ErrorCode, WITHDRAW_ADDRESS_LABEL_MAX } from '@repo/core';
import { useI18n } from '#imports';
import { apiFailure, type ApiFailure } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import InlineError from '~/shared/components/inline-error.vue';
import LoadError from '~/shared/components/load-error.vue';
import { useFormat } from '~/shared/composables/use-format';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '~/shared/ui/dialog';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '~/shared/ui/select';
import { Skeleton } from '~/shared/ui/skeleton';
import { Switch } from '~/shared/ui/switch';
import { useAuthMethods } from '~/features/auth';
import { useStepUp } from '../composables/use-step-up';
import { useWithdrawAddresses } from '../composables/use-withdraw-addresses';
import { isUsableAddress, isWalletAddress } from '../wallet-rules';
import WalletStepUpCode from './wallet-step-up-code.vue';

/**
 * XUI-24, WAL-29: the withdraw address book. The whitelist switch, the saved addresses with the
 * time each becomes usable, and the add form. A change the server answers with
 * `STEP_UP_REQUIRED` emails a code (SEC-9) and is sent again once the code is verified.
 */
const props = defineProps<{ chainIds: number[] }>();

const { t, locale } = useI18n();
const walletError = useErrorMessage('wallet');
const book = useWithdrawAddresses();
const stepUp = useStepUp();
// SEC-9: with codes off the step-up is a password re-entry, and the copy says so
const methods = useAuthMethods();
const byPassword = computed(() => !methods.emailCode.value);
const fmt = useFormat();

type Change = () => Promise<ApiFailure | null>;
/** The change waiting for the code, and what to do once it went through. */
const waiting = ref<{ change: Change; done: () => void } | null>(null);
const failure = ref<ApiFailure | null>(null);
const chainId = ref('');
const address = ref('');
const label = ref('');

const message = computed(() => walletError(failure.value));
const codeMessage = computed(() => walletError(stepUp.failure.value));
const busy = computed(() => book.saving.value || stepUp.pending.value);
const canAdd = computed(() => chainId.value !== '' && address.value.trim() !== '' && !busy.value);

watch(
  () => props.chainIds,
  (ids) => {
    if (!chainId.value && ids[0] !== undefined) chainId.value = String(ids[0]);
  },
  { immediate: true },
);

onMounted(book.refresh);

async function run(change: Change, done: () => void) {
  failure.value = null;
  const result = await change();
  if (result?.code === ErrorCode.STEP_UP_REQUIRED) {
    stepUp.reset();
    if (byPassword.value || (await stepUp.request(locale.value === 'vi' ? 'vi' : 'en')))
      waiting.value = { change, done };
    else failure.value = stepUp.failure.value;
    return;
  }
  waiting.value = null;
  failure.value = result;
  if (!result) done();
}

async function confirm(secret: string) {
  const next = waiting.value;
  if (!next) return;
  const ok = byPassword.value ? await stepUp.verifyPassword(secret) : await stepUp.verify(secret);
  if (!ok) return;
  waiting.value = null;
  await run(next.change, next.done);
}

function toggle(value: boolean) {
  void run(
    () => book.setEnabled(value),
    () =>
      pushAlert(t(value ? 'wallet.addresses.turnedOn' : 'wallet.addresses.turnedOff'), { status: 'success' }),
  );
}

function add() {
  if (!isWalletAddress(address.value)) {
    failure.value = apiFailure(ErrorCode.INVALID_ADDRESS);
    return;
  }
  const input = {
    chainId: Number(chainId.value),
    address: address.value.trim(),
    label: label.value.trim(),
  };
  void run(
    () => book.add(input),
    () => {
      address.value = '';
      label.value = '';
      pushAlert(t('wallet.addresses.added'), { status: 'success' });
    },
  );
}

function remove(id: string) {
  void run(
    () => book.remove(id),
    () => pushAlert(t('wallet.addresses.removed'), { status: 'success' }),
  );
}
</script>

<template>
  <Card class="flex flex-col gap-4 p-4">
    <div class="flex flex-col gap-1">
      <h2 class="text-base font-semibold">{{ $t('wallet.addresses.title') }}</h2>
      <p class="text-sm text-muted-foreground">
        {{ $t(byPassword ? 'wallet.addresses.descriptionPassword' : 'wallet.addresses.description') }}
      </p>
    </div>

    <LoadError
      v-if="book.loadFailure.value && !book.loaded.value"
      :message="walletError(book.loadFailure.value)"
      @retry="book.refresh"
    />
    <Skeleton v-else-if="!book.loaded.value" class="h-24 rounded-xl" />
    <template v-else>
      <InlineError v-if="book.loadFailure.value" :failure="book.loadFailure.value" @retry="book.refresh" />

      <div class="flex items-center gap-3">
        <Switch
          id="wallet-whitelist-enabled"
          :model-value="book.enabled.value"
          :disabled="busy"
          @update:model-value="toggle"
        />
        <Label for="wallet-whitelist-enabled">{{ $t('wallet.addresses.onlyListed') }}</Label>
      </div>

      <p v-if="!book.addresses.value.length" class="text-sm text-muted-foreground">
        {{ $t('wallet.addresses.empty') }}
      </p>
      <ul v-else class="flex flex-col">
        <li
          v-for="a in book.addresses.value"
          :key="a.id"
          class="flex flex-wrap items-center justify-between gap-2 border-t border-border py-2"
        >
          <div class="flex min-w-0 flex-col">
            <span v-if="a.label" class="text-sm font-medium">{{ a.label }}</span>
            <span class="break-all font-mono text-xs">{{ a.address }}</span>
            <span class="text-xs text-muted-foreground">{{
              $t('wallet.withdraw.chain', { chain: a.chainId })
            }}</span>
          </div>
          <div class="flex items-center gap-2">
            <Badge variant="outline">
              {{
                isUsableAddress(a.usableAt, Date.now())
                  ? $t('wallet.addresses.usable')
                  : $t('wallet.addresses.usableFrom', { time: fmt.dateTime(a.usableAt) })
              }}
            </Badge>
            <Button
              type="button"
              variant="outline"
              size="sm"
              :disabled="busy"
              :aria-label="$t('wallet.addresses.removeLabel', { address: a.address })"
              @click="remove(a.id)"
            >
              {{ $t('wallet.addresses.remove') }}
            </Button>
          </div>
        </li>
      </ul>

      <form
        class="grid gap-3 lg:grid-cols-[10rem_minmax(0,1fr)_12rem_auto] lg:items-end"
        @submit.prevent="add"
      >
        <div class="flex flex-col gap-2">
          <Label for="wallet-whitelist-network">{{ $t('wallet.withdraw.network') }}</Label>
          <Select v-model="chainId">
            <SelectTrigger id="wallet-whitelist-network" class="w-full"><SelectValue /></SelectTrigger>
            <SelectContent>
              <SelectItem v-for="c in chainIds" :key="c" :value="String(c)">
                {{ $t('wallet.withdraw.chain', { chain: c }) }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="flex flex-col gap-2">
          <Label for="wallet-whitelist-address">{{ $t('wallet.withdraw.address') }}</Label>
          <Input
            id="wallet-whitelist-address"
            v-model="address"
            autocomplete="off"
            spellcheck="false"
            class="font-mono text-sm"
            :placeholder="`0x${String.fromCharCode(8230)}`"
          />
        </div>
        <div class="flex flex-col gap-2">
          <Label for="wallet-whitelist-label">{{ $t('wallet.addresses.label') }}</Label>
          <Input
            id="wallet-whitelist-label"
            v-model="label"
            autocomplete="off"
            :maxlength="WITHDRAW_ADDRESS_LABEL_MAX"
          />
        </div>
        <Button type="submit" :disabled="!canAdd">{{ $t('wallet.addresses.add') }}</Button>
      </form>

      <SharedFormError :message="message" />
    </template>

    <Dialog :open="!!waiting" @update:open="(v: boolean) => !v && (waiting = null)">
      <DialogContent class="max-w-md rounded-xl">
        <DialogHeader>
          <DialogTitle>{{ $t('wallet.addresses.confirmTitle') }}</DialogTitle>
          <DialogDescription>{{
            $t(byPassword ? 'wallet.stepUp.passwordPrompt' : 'wallet.addresses.codeSent')
          }}</DialogDescription>
        </DialogHeader>
        <WalletStepUpCode
          :busy="busy"
          :by-password="byPassword"
          :message="codeMessage"
          :submit-label="$t('wallet.addresses.confirm')"
          @submit="confirm"
          @back="waiting = null"
        />
      </DialogContent>
    </Dialog>
  </Card>
</template>

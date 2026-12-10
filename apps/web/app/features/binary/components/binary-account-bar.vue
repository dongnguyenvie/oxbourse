<script setup lang="ts">
import { computed } from 'vue';
import { Button } from '~/shared/ui/button';
import { Badge } from '~/shared/ui/badge';
import SharedFormError from '~/shared/components/form-error.vue';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import { formatStake } from '../binary-format';
import type { useBinaryAccount } from '../composables/use-binary-account';

/**
 * PAP-3: the active mode on the trading screen, the explicit paper / live switch, the balance
 * the stakes come from, and the paper faucet (PAP-5) with the move to the `binary` wallet.
 */
const props = defineProps<{ account: ReturnType<typeof useBinaryAccount> }>();
const errorMessage = useErrorMessage('binary');
const otherBook = computed(() => (props.account.book.value === 'paper' ? 'real' : 'paper'));
const canClaim = computed(() => {
  const { book, paper } = props.account;
  const next = paper.value?.nextClaimAt;
  return book.value === 'paper' && (!next || Date.parse(next) <= Date.now());
});
</script>

<template>
  <div class="flex flex-col gap-3 rounded-xl border border-border bg-card p-3">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-3">
        <Badge
          v-if="account.opened.value"
          variant="soft"
          :tone="account.book.value === 'paper' ? 'warning' : 'success'"
          data-testid="mode-badge"
        >
          {{ $t(`binary.mode.${account.book.value}`) }}
        </Badge>
        <Button
          v-if="account.opened.value"
          type="button"
          size="sm"
          variant="outline"
          data-testid="switch-book"
          @click="account.setBook(otherBook)"
        >
          {{ $t(`binary.mode.switchTo.${otherBook}`) }}
        </Button>
      </div>
      <div class="text-right">
        <p class="text-xs text-muted-foreground">{{ $t('binary.balance.binary') }}</p>
        <p class="font-mono text-lg font-bold tabular-nums" data-testid="binary-balance">
          {{ account.loaded.value ? formatStake(account.binaryMinor.value, account.scale.value) : '–' }}
          <span class="text-xs font-medium text-muted-foreground">{{ $t('binary.asset') }}</span>
        </p>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <Button
        v-if="account.opened.value && account.book.value === 'paper'"
        type="button"
        size="sm"
        variant="outline"
        :disabled="!canClaim || account.busy.value"
        data-testid="claim"
        @click="account.claim()"
      >
        {{ $t('binary.paper.claim') }}
      </Button>
      <Button
        v-if="account.fundingMinor.value > 0n"
        type="button"
        size="sm"
        variant="outline"
        :disabled="account.busy.value"
        data-testid="move-funds"
        @click="account.moveFundingToBinary()"
      >
        {{
          $t('binary.balance.move', { amount: formatStake(account.fundingMinor.value, account.scale.value) })
        }}
      </Button>
    </div>
    <SharedFormError :message="errorMessage(account.failure.value)" />
  </div>
</template>

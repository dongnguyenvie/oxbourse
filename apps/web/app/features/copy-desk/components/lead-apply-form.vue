<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from '#imports';
import {
  LEAD_BIO_MAX,
  LEAD_MIN_ACCOUNT_AGE_DAYS,
  LEAD_MIN_BALANCE,
  LEAD_MIN_CLOSED_TRADES,
  LEAD_NICKNAME_MAX,
  LEAD_NICKNAME_MIN,
} from '@repo/core';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { ApiFailure } from '~/core/api/api-errors';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { Button } from '~/shared/ui/button';
import { Card } from '~/shared/ui/card';
import { Input } from '~/shared/ui/input';
import { Label } from '~/shared/ui/label';
import { Textarea } from '~/shared/ui/textarea';
import { useApplyLead } from '../composables/use-apply-lead';

/** XUI-21: the lead trader application (CPY-5), with the requirements of CPY-6. */
const emit = defineEmits<{ applied: [] }>();
const { t } = useI18n();
const deskError = useErrorMessage('copyDesk');
const { apply, pending } = useApplyLead();
const nickname = ref('');
const bio = ref('');
const failure = ref<ApiFailure | null>(null);
const message = computed(() => deskError(failure.value));

async function submit() {
  const result = await apply(nickname.value, bio.value);
  failure.value = result.failure;
  if (result.failure) return;
  pushAlert(t('copyDesk.apply.done'), { status: 'success' });
  emit('applied');
}
</script>

<template>
  <Card class="flex max-w-lg flex-col gap-4 p-4">
    <div class="flex flex-col gap-1">
      <h2 class="text-lg font-bold">{{ $t('copyDesk.apply.title') }}</h2>
      <p class="text-sm text-muted-foreground">
        {{
          $t('copyDesk.apply.requirements', {
            days: LEAD_MIN_ACCOUNT_AGE_DAYS,
            balance: LEAD_MIN_BALANCE,
            trades: LEAD_MIN_CLOSED_TRADES,
          })
        }}
      </p>
    </div>
    <form class="flex flex-col gap-3" @submit.prevent="submit">
      <div class="flex flex-col gap-1">
        <Label for="lead-nickname">{{ $t('copyDesk.apply.nickname') }}</Label>
        <Input id="lead-nickname" v-model="nickname" :maxlength="LEAD_NICKNAME_MAX" autocomplete="off" />
        <p class="text-xs text-muted-foreground">
          {{ $t('copyDesk.apply.nicknameHint', { min: LEAD_NICKNAME_MIN, max: LEAD_NICKNAME_MAX }) }}
        </p>
      </div>
      <div class="flex flex-col gap-1">
        <Label for="lead-bio">{{ $t('copyDesk.apply.bio') }}</Label>
        <Textarea id="lead-bio" v-model="bio" :maxlength="LEAD_BIO_MAX" rows="4" />
      </div>
      <SharedFormError :message="message" />
      <Button type="submit" class="self-start" :disabled="pending || nickname.trim() === ''">{{
        $t('copyDesk.apply.submit')
      }}</Button>
    </form>
  </Card>
</template>

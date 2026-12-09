<script setup lang="ts">
import { PermissionKey } from '@repo/core';
import { ROUTES } from '~/core/navigation/routes';
import { SupportRequestStatus } from '@repo/core';
import { useAdminFormat, useAdminPermissions } from '~/features/admin';
import type { ActionResult } from '~/core/api/api-errors';
import type { SupportRequestRow } from '../composables/use-support-requests';
import { computed, ref, watch } from 'vue';
import { useI18n } from '#imports';
import { NuxtLink } from '#components';
import { pushAlert } from '~/core/shell/alerts-store';
import SharedFormError from '~/shared/components/form-error.vue';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Checkbox } from '~/shared/ui/checkbox';
import { Label } from '~/shared/ui/label';
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '~/shared/ui/sheet';
import { Textarea } from '~/shared/ui/textarea';

/**
 * One support ticket (APP-19, ADM-32): requester, member link when signed in,
 * app version / platform, message; closing takes a note that stays internal
 * unless "Email this note" is ticked.
 */
const props = defineProps<{
  request: SupportRequestRow | null;
  closing: boolean;
  /** Translated failure of the last close (`NOTE_REQUIRED`, `NO_RECIPIENT`, …). */
  error: string | null;
  close: (id: string, note: string, replyToMember: boolean) => Promise<ActionResult<SupportRequestRow>>;
}>();
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const { formatDateTime, formatEnum, formatLanguage } = useAdminFormat();
const { can } = useAdminPermissions();

const note = ref('');
const reply = ref(false);

watch(
  () => props.request?.id,
  () => {
    note.value = '';
    reply.value = false;
  },
);

const canClose = computed(
  () => props.request?.status === SupportRequestStatus.OPEN && can(PermissionKey.SUPPORT_REPLY),
);
/** APP-19: an emailed reply needs the note. */
const missingNote = computed(() => reply.value && !note.value.trim());

async function submit() {
  if (!props.request || missingNote.value) return;
  const result = await props.close(props.request.id, note.value, reply.value);
  if (!result.failure)
    pushAlert(t(reply.value ? 'admin.support.closedAndReplied' : 'admin.support.closed'), {
      status: 'success',
    });
}
</script>

<template>
  <Sheet v-model:open="open">
    <SheetContent class="w-full overflow-y-auto sm:max-w-lg">
      <template v-if="request">
        <SheetHeader>
          <SheetTitle>{{ $t(`admin.support.category.${request.category}`) }}</SheetTitle>
          <SheetDescription>{{ formatDateTime(request.createdAt) }}</SheetDescription>
        </SheetHeader>

        <div class="space-y-5 px-4 pb-6 text-sm">
          <dl class="grid grid-cols-[8rem_1fr] gap-x-3 gap-y-2">
            <dt class="text-muted-foreground">{{ $t('admin.support.columns.status') }}</dt>
            <dd>
              <Badge
                variant="soft"
                :tone="request.status === SupportRequestStatus.OPEN ? 'plum' : 'success'"
                >{{ $t(`admin.support.status.${request.status}`) }}</Badge
              >
            </dd>
            <dt class="text-muted-foreground">{{ $t('admin.support.member') }}</dt>
            <dd>
              <NuxtLink
                v-if="request.userId && can(PermissionKey.USER_READ)"
                :to="ROUTES.admin.userDetail(request.userId)"
                class="text-primary underline"
              >
                {{ request.memberFirstName ?? $t('admin.detail.noName') }}
              </NuxtLink>
              <span v-else-if="request.userId">{{
                request.memberFirstName ?? $t('admin.detail.noName')
              }}</span>
              <span v-else class="text-muted-foreground">{{ $t('admin.support.signedOut') }}</span>
            </dd>
            <dt class="text-muted-foreground">{{ $t('admin.support.columns.email') }}</dt>
            <dd class="break-all">{{ request.email ?? request.accountEmail ?? '—' }}</dd>
            <dt class="text-muted-foreground">{{ $t('admin.support.app') }}</dt>
            <dd>
              {{
                [
                  request.platform && formatEnum('admin.metrics.platforms', request.platform),
                  request.appVersion,
                ]
                  .filter(Boolean)
                  .join(' · ') || '—'
              }}
            </dd>
            <dt class="text-muted-foreground">{{ $t('admin.support.locale') }}</dt>
            <dd>{{ formatLanguage(request.locale) }}</dd>
            <template v-if="request.closedAt">
              <dt class="text-muted-foreground">{{ $t('admin.support.closedAt') }}</dt>
              <dd>{{ formatDateTime(request.closedAt) }}</dd>
            </template>
          </dl>

          <div class="space-y-1">
            <h3 class="font-medium">{{ $t('admin.support.message') }}</h3>
            <p class="whitespace-pre-wrap rounded-md bg-muted p-3">{{ request.message }}</p>
          </div>

          <div v-if="request.adminNote" class="space-y-1">
            <h3 class="font-medium">{{ $t('admin.support.note') }}</h3>
            <p class="whitespace-pre-wrap rounded-md border border-border p-3">{{ request.adminNote }}</p>
          </div>

          <form v-if="canClose" class="space-y-3 border-t border-border pt-4" @submit.prevent="submit">
            <div class="space-y-2">
              <Label for="support-note">{{ $t('admin.support.note') }}</Label>
              <Textarea
                id="support-note"
                v-model="note"
                rows="5"
                :placeholder="$t('admin.support.notePlaceholder')"
              />
            </div>
            <label class="flex items-start gap-2">
              <Checkbox v-model="reply" class="mt-0.5" />
              <span>
                {{ $t('admin.support.replyToMember') }}
                <span class="block text-muted-foreground">{{ $t('admin.support.replyHint') }}</span>
              </span>
            </label>
            <SharedFormError v-if="missingNote" :message="$t('admin.support.noteRequired')" />
            <SharedFormError v-else-if="error" :message="error" />
            <div class="flex justify-end">
              <Button type="submit" :disabled="closing || missingNote">
                {{ reply ? $t('admin.support.closeAndReply') : $t('admin.support.close') }}
              </Button>
            </div>
          </form>
        </div>
      </template>
    </SheetContent>
  </Sheet>
</template>

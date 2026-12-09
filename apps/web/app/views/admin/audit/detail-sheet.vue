<script setup lang="ts">
import { ROUTES } from '~/core/navigation/routes';
import { useAuditActionLabel, type AuditLogRow } from '~/features/admin-audit';
import { useAdminFormat, AdminJsonDiff } from '~/features/admin';
import { NuxtLink } from '#components';
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from '~/shared/ui/sheet';

defineProps<{ selected: AuditLogRow | null }>();
const sheetOpen = defineModel<boolean>('open', { required: true });

const { formatDateTime } = useAdminFormat();
const actionLabel = useAuditActionLabel();
</script>

<template>
  <Sheet v-model:open="sheetOpen">
    <SheetContent class="w-full overflow-y-auto sm:max-w-2xl">
      <SheetHeader v-if="selected">
        <SheetTitle>{{ actionLabel(selected.action) }}</SheetTitle>
        <SheetDescription>
          {{ formatDateTime(selected.createdAt) }} ·
          <span class="font-mono text-xs">{{ selected.action }}</span>
        </SheetDescription>
      </SheetHeader>
      <div v-if="selected" class="space-y-4 px-4 pb-6">
        <dl class="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-2 text-sm">
          <dt class="text-muted-foreground">{{ $t('admin.audit.columns.actor') }}</dt>
          <dd>{{ selected.actorEmail ?? selected.actorId ?? $t('admin.audit.system') }}</dd>
          <dt class="text-muted-foreground">{{ $t('admin.audit.columns.entity') }}</dt>
          <dd class="font-mono text-xs">
            {{ [selected.entityType, selected.entityId].filter(Boolean).join(' · ') }}
          </dd>
          <template v-if="selected.targetUserId">
            <dt class="text-muted-foreground">{{ $t('admin.audit.columns.target') }}</dt>
            <dd>
              <NuxtLink
                :to="ROUTES.admin.userDetail(selected.targetUserId)"
                class="font-mono text-xs underline underline-offset-2"
              >
                {{ selected.targetUserId }}
              </NuxtLink>
            </dd>
          </template>
          <template v-if="selected.requestId">
            <dt class="text-muted-foreground">{{ $t('admin.audit.requestId') }}</dt>
            <dd class="font-mono text-xs">{{ selected.requestId }}</dd>
          </template>
        </dl>
        <AdminJsonDiff :before="selected.before" :after="selected.after" />
      </div>
    </SheetContent>
  </Sheet>
</template>

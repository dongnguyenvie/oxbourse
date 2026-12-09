<script setup lang="ts">
import { ArrowLeft } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { ModerationActionType } from '@repo/core';
import {
  useAdminErrorMessage,
  useAdminFormat,
  ACTION_PERMISSION,
  availableActions,
  useAdminPermissions,
} from '~/features/admin';
import { useAdminUser, AdminUsersActionDialog, AdminUsersMemberStatusBadge } from '~/features/admin-users';
import ModerationTab from './moderation-tab.vue';
import PhotosTab from './photos-tab.vue';
import ProfileTab from './profile-tab.vue';
import ReportsTab from './reports-tab.vue';
import SessionsTab from './sessions-tab.vue';
import { computed, ref } from 'vue';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Badge } from '~/shared/ui/badge';
import { Button } from '~/shared/ui/button';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';

/** User detail (admin.md Screens, ADM-17, ADM-19): account, photos, reports, moderation history, sessions; sanction actions. */
const props = defineProps<{ id: string }>();

const { t } = useI18n();
const { can } = useAdminPermissions();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();

const { user, loading, failure, refresh } = useAdminUser(() => props.id);

useHead({ title: () => user.value?.profile.firstName ?? t('admin.detail.title') });

const actions = computed(() =>
  user.value
    ? availableActions(user.value.account.status).filter((action) => can(ACTION_PERMISSION[action]))
    : [],
);
const dialogOpen = ref(false);
const dialogAction = ref<ModerationActionType | null>(null);
function startAction(action: ModerationActionType) {
  dialogAction.value = action;
  dialogOpen.value = true;
}

const openFlags = computed(() => user.value?.flags.filter((flag) => !flag.resolvedAt) ?? []);
</script>

<template>
  <section class="w-full space-y-4">
    <NuxtLink
      :to="ROUTES.admin.users"
      class="inline-flex items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
    >
      <ArrowLeft class="size-4" /> {{ $t('admin.detail.back') }}
    </NuxtLink>

    <SharedSpinner v-if="loading" pane />
    <Alert v-else-if="failure && !user" variant="destructive">
      <AlertDescription>{{ errorMessage(failure) }}</AlertDescription>
    </Alert>

    <template v-else-if="user">
      <header class="flex flex-wrap items-start justify-between gap-4">
        <div class="space-y-2">
          <h1 class="text-2xl font-extrabold">
            {{ user.profile.firstName ?? $t('admin.detail.noName') }}
          </h1>
          <div class="flex flex-wrap items-center gap-2">
            <AdminUsersMemberStatusBadge :status="user.account.status" />
            <Badge v-for="flag in openFlags" :key="flag.id" variant="soft" tone="warning">
              {{
                $t('admin.detail.flag', {
                  type: $t(`admin.queues.flagTypes.${flag.type}`),
                  priority: flag.priority,
                })
              }}
            </Badge>
            <span v-if="user.account.suspendedUntil" class="text-sm text-muted-foreground">
              {{ $t('admin.detail.suspendedUntil', { date: formatDateTime(user.account.suspendedUntil) }) }}
            </span>
          </div>
          <p class="font-mono text-xs text-muted-foreground">{{ user.id }}</p>
        </div>
        <div class="flex flex-wrap gap-2">
          <Button
            v-for="action in actions"
            :key="action"
            :variant="
              action === ModerationActionType.RESTORE
                ? 'default'
                : action === ModerationActionType.BAN || action === ModerationActionType.SUSPEND
                  ? 'destructive'
                  : 'outline'
            "
            size="sm"
            @click="startAction(action)"
          >
            {{ $t(`admin.actions.${action.toLowerCase()}.button`) }}
          </Button>
        </div>
      </header>

      <Tabs default-value="profile" class="w-full">
        <TabsList>
          <TabsTrigger value="profile">{{ $t('admin.detail.tabs.profile') }}</TabsTrigger>
          <TabsTrigger value="photos"
            >{{ $t('admin.detail.tabs.photos') }} ({{ user.photos.length }})</TabsTrigger
          >
          <TabsTrigger value="reports">
            {{ $t('admin.detail.tabs.reports') }} ({{ user.reportsReceived.length }})
          </TabsTrigger>
          <TabsTrigger value="moderation">{{ $t('admin.detail.tabs.moderation') }}</TabsTrigger>
          <TabsTrigger value="sessions"
            >{{ $t('admin.detail.tabs.sessions') }} ({{ user.sessions.length }})</TabsTrigger
          >
        </TabsList>

        <TabsContent value="profile">
          <ProfileTab :user="user" />
        </TabsContent>

        <TabsContent value="photos">
          <PhotosTab :user="user" />
        </TabsContent>

        <TabsContent value="reports">
          <ReportsTab :user="user" />
        </TabsContent>

        <TabsContent value="moderation">
          <ModerationTab :user="user" />
        </TabsContent>

        <TabsContent value="sessions">
          <SessionsTab :user="user" />
        </TabsContent>
      </Tabs>

      <AdminUsersActionDialog
        v-model:open="dialogOpen"
        :user-id="user.id"
        :action="dialogAction"
        @done="refresh"
      />
    </template>
  </section>
</template>

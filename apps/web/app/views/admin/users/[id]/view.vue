<script setup lang="ts">
import { ArrowLeft } from 'lucide-vue-next';
import { ROUTES } from '~/core/navigation/routes';
import { useAdminErrorMessage, useAdminFormat } from '~/features/admin';
import { useAdminUser, AdminUsersMemberStatusBadge } from '~/features/admin-users';
import ProfileTab from './profile-tab.vue';
import SessionsTab from './sessions-tab.vue';
import { useHead, useI18n } from '#imports';
import { NuxtLink } from '#components';
import SharedSpinner from '~/shared/components/spinner.vue';
import { Alert, AlertDescription } from '~/shared/ui/alert';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '~/shared/ui/tabs';

/** User detail (admin.md Screens, ADM-17, ADM-19): account, profile, sessions. */
const props = defineProps<{ id: string }>();

const { t } = useI18n();
const errorMessage = useAdminErrorMessage();
const { formatDateTime } = useAdminFormat();

const { user, loading, failure } = useAdminUser(() => props.id);

useHead({ title: () => user.value?.profile.firstName ?? t('admin.detail.title') });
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
            <span v-if="user.account.suspendedUntil" class="text-sm text-muted-foreground">
              {{ $t('admin.detail.suspendedUntil', { date: formatDateTime(user.account.suspendedUntil) }) }}
            </span>
          </div>
          <p class="font-mono text-xs text-muted-foreground">{{ user.id }}</p>
        </div>
      </header>

      <Tabs default-value="profile" class="w-full">
        <TabsList>
          <TabsTrigger value="profile">{{ $t('admin.detail.tabs.profile') }}</TabsTrigger>
          <TabsTrigger value="sessions"
            >{{ $t('admin.detail.tabs.sessions') }} ({{ user.sessions.length }})</TabsTrigger
          >
        </TabsList>

        <TabsContent value="profile">
          <ProfileTab :user="user" />
        </TabsContent>

        <TabsContent value="sessions">
          <SessionsTab :user="user" />
        </TabsContent>
      </Tabs>
    </template>
  </section>
</template>

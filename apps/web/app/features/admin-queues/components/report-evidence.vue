<script setup lang="ts">
import { MessageKind } from '@repo/core';
import { ImageOff } from 'lucide-vue-next';
import type { AdminReportDetail } from '../composables/use-admin-report';
import { useAdminFormat } from '~/features/admin';
import { computed } from 'vue';
import { Badge } from '~/shared/ui/badge';
import { Card, CardContent, CardHeader, CardTitle } from '~/shared/ui/card';
import { formatDuration } from '~/shared/utils/format-duration';

/** Shapes the API stores (safety report-evidence.service); read defensively, they are JSON. */
interface ProfileSnapshot {
  firstName?: string | null;
  bio?: string | null;
  jobTitle?: string | null;
  company?: string | null;
  school?: string | null;
}
interface ChatMessage {
  id: string;
  senderId: string;
  kind: string;
  text: string | null;
  createdAt: string;
  photoStatus: string | null;
  gifUrl?: string | null;
  voiceDurationMs?: number | null;
  unsentAt?: string | null;
}
interface ChatSnapshot {
  purged?: boolean;
  messages?: ChatMessage[];
}

/**
 * MOD-14 evidence of one report: the target's profile as it was, its photos,
 * and the chat transcript with both sides and timestamps (null without
 * `evidence:read`).
 */
const props = defineProps<{
  evidence: AdminReportDetail['evidence'];
  reporterId: string;
  reportedId: string;
  targetName: string;
}>();

const { formatDateTime } = useAdminFormat();

/** `m:ss` of a voice note. */
const duration = (ms: number | null | undefined) => (ms ? formatDuration(ms, { round: 'up' }) : '');

const PROFILE_FIELDS = ['firstName', 'jobTitle', 'company', 'school', 'bio'] as const;

const items = computed(() =>
  (props.evidence ?? []).map((row) => {
    const chat = (row.chatSnapshot ?? null) as ChatSnapshot | null;
    const chatPhotoOf = new Map((row.chatPhotos ?? []).map((photo) => [photo.photoId, photo.url]));
    const voiceOf = new Map((row.chatVoices ?? []).map((voice) => [voice.photoId, voice.url]));
    return {
      ...row,
      profile: (row.profileSnapshot ?? null) as ProfileSnapshot | null,
      chat,
      messages: (chat?.messages ?? []).map((message) => ({
        ...message,
        photoUrl: chatPhotoOf.get(message.id) ?? null,
        voiceUrl: voiceOf.get(message.id) ?? null,
      })),
    };
  }),
);
</script>

<template>
  <div class="space-y-4">
    <p v-if="items.length === 0" class="text-sm text-muted-foreground">
      {{ $t('admin.queues.evidence.none') }}
    </p>

    <Card v-for="item in items" :key="item.id" class="gap-4">
      <CardHeader>
        <CardTitle class="text-base">{{
          $t('admin.queues.evidence.title', { date: formatDateTime(item.createdAt) })
        }}</CardTitle>
      </CardHeader>
      <CardContent class="grid gap-6 lg:grid-cols-2">
        <div class="space-y-3">
          <h3 class="text-sm font-semibold">{{ $t('admin.queues.evidence.profile') }}</h3>
          <dl v-if="item.profile" class="grid grid-cols-[7rem_1fr] gap-x-4 gap-y-1 text-sm">
            <template v-for="key in PROFILE_FIELDS" :key="key">
              <dt class="text-muted-foreground">{{ $t(`admin.queues.evidence.fields.${key}`) }}</dt>
              <dd class="whitespace-pre-line">{{ item.profile[key] || '—' }}</dd>
            </template>
          </dl>
          <p v-else class="text-sm text-muted-foreground">{{ $t('admin.queues.evidence.noProfile') }}</p>
          <div v-if="item.photos?.length" class="grid grid-cols-3 gap-2">
            <a
              v-for="photo in item.photos"
              :key="photo.url"
              :href="photo.url"
              target="_blank"
              rel="noopener noreferrer"
            >
              <img
                :src="photo.url"
                alt=""
                class="aspect-[3/4] w-full rounded-md border object-cover"
                loading="lazy"
              />
            </a>
          </div>
        </div>

        <div class="space-y-3">
          <h3 class="text-sm font-semibold">{{ $t('admin.queues.evidence.chat') }}</h3>
          <p v-if="!item.chat" class="text-sm text-muted-foreground">
            {{ $t('admin.queues.evidence.noChat') }}
          </p>
          <p v-else-if="item.chat.purged" class="text-sm text-muted-foreground">
            {{ $t('admin.queues.evidence.purged') }}
          </p>
          <p v-else-if="item.messages.length === 0" class="text-sm text-muted-foreground">
            {{ $t('admin.queues.evidence.noMessages') }}
          </p>
          <ol v-else class="max-h-[32rem] space-y-2 overflow-y-auto rounded-md border p-3">
            <li
              v-for="message in item.messages"
              :key="message.id"
              class="flex flex-col"
              :class="message.senderId === reportedId ? 'items-start' : 'items-end'"
            >
              <span class="text-2xs text-muted-foreground">
                {{
                  message.senderId === reportedId
                    ? targetName
                    : message.senderId === reporterId
                      ? $t('admin.queues.evidence.reporter')
                      : message.senderId
                }}
                · {{ formatDateTime(message.createdAt) }}
                <Badge v-if="message.unsentAt" variant="outline" class="ml-1 px-1 py-0 text-3xs">
                  {{ $t('admin.queues.evidence.unsent', { date: formatDateTime(message.unsentAt) }) }}
                </Badge>
              </span>
              <div
                class="max-w-[85%] rounded-lg px-3 py-2 text-sm"
                :class="message.senderId === reportedId ? 'bg-muted' : 'bg-primary/10'"
              >
                <a v-if="message.photoUrl" :href="message.photoUrl" target="_blank" rel="noopener noreferrer">
                  <img :src="message.photoUrl" alt="" class="max-h-48 rounded-md" loading="lazy" />
                </a>
                <a
                  v-else-if="message.gifUrl"
                  :href="message.gifUrl"
                  target="_blank"
                  rel="noopener noreferrer"
                >
                  <img
                    :src="message.gifUrl"
                    :alt="$t('admin.queues.evidence.gifAlt')"
                    class="max-h-48 rounded-md"
                    loading="lazy"
                  />
                </a>
                <div v-else-if="message.voiceUrl" class="flex items-center gap-2">
                  <audio :src="message.voiceUrl" controls preload="none" class="h-9 max-w-64" />
                  <span v-if="message.voiceDurationMs" class="text-xs text-muted-foreground tabular-nums">{{
                    duration(message.voiceDurationMs)
                  }}</span>
                </div>
                <span
                  v-else-if="message.kind !== MessageKind.TEXT && !message.text"
                  class="inline-flex items-center gap-1 text-muted-foreground"
                >
                  <ImageOff class="size-4" /> {{ message.kind }}
                </span>
                <p v-if="message.text" class="whitespace-pre-line break-words">{{ message.text }}</p>
              </div>
            </li>
          </ol>
        </div>
      </CardContent>
    </Card>
  </div>
</template>

<script setup lang="ts">
import { AlertCircle, MoreHorizontal, Undo2 } from 'lucide-vue-next';
import { ChatMessageKind } from '~/core/api/__generated__/member/models';
import { apiFailure, WebErrorCode } from '~/core/api/api-errors';
import { useErrorMessage } from '~/core/api/composables/use-error-message';
import type { ChatBubble } from '../chat-types';
import { computed } from 'vue';
import { useFormat } from '~/shared/composables/use-format';
import { Button } from '~/shared/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';

/**
 * One message: text with line breaks kept, a photo that opens the lightbox,
 * or the "Message unsent" placeholder
 * on both sides (CHA-91). My own messages still `unsendable` get a hover
 * menu with Unsend (CHA-94).
 */
const props = defineProps<{ bubble: ChatBubble; unsendable?: boolean }>();
const emit = defineEmits<{
  open: [url: string];
  expired: [id: string];
  retry: [];
  discard: [];
  unsend: [];
}>();

const fmt = useFormat();
const errorMessage = useErrorMessage('chat');
const time = computed(() => fmt.time(props.bubble.createdAt));

function onExpired() {
  if (props.bubble.id) emit('expired', props.bubble.id);
}
</script>

<template>
  <div class="group flex flex-col" :class="bubble.mine ? 'items-end' : 'items-start'">
    <div class="flex max-w-[80%] items-center gap-1">
      <DropdownMenu v-if="unsendable">
        <DropdownMenuTrigger as-child>
          <Button
            variant="ghost"
            size="icon"
            class="size-8 shrink-0 rounded-full opacity-0 group-hover:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100"
            :aria-label="$t('chat.unsend.menu')"
          >
            <MoreHorizontal class="size-4" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" class="min-w-36">
          <DropdownMenuItem @select="emit('unsend')">
            <Undo2 class="size-4" />
            {{ $t('chat.unsend.action') }}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      <p
        v-if="bubble.unsentAt"
        class="rounded-[1.25rem] border border-dashed border-border px-3.5 py-2.5 text-sm italic text-muted-foreground"
        :title="time"
      >
        {{ $t('chat.unsentMessage') }}
      </p>
      <button
        v-else-if="bubble.kind === ChatMessageKind.PHOTO"
        type="button"
        class="overflow-hidden rounded-[1.25rem] bg-muted"
        :class="{ 'opacity-60': bubble.local === 'pending' }"
        :title="time"
        :aria-label="$t('chat.openPhoto')"
        :disabled="!bubble.photoUrl"
        @click="bubble.photoUrl && emit('open', bubble.photoUrl)"
      >
        <img
          v-if="bubble.photoUrl"
          :src="bubble.photoUrl"
          alt=""
          class="max-h-80 max-w-64 object-cover"
          loading="lazy"
          @error="onExpired"
        />
        <span v-else class="block size-48" />
      </button>
      <p
        v-else
        class="min-w-0 whitespace-pre-wrap break-words rounded-[1.25rem] px-3.5 py-2.5 text-15 leading-snug"
        :class="[
          bubble.mine
            ? 'rounded-br-md bg-plum text-white'
            : 'rounded-bl-md border border-border bg-card text-card-foreground',
          { 'opacity-60': bubble.local === 'pending' },
        ]"
        :title="time"
      >
        {{ bubble.text }}
      </p>
    </div>

    <span v-if="bubble.local === 'failed'" class="mt-1 flex items-center gap-2 text-xs text-destructive">
      <AlertCircle class="size-3.5" />
      {{ errorMessage(bubble.failure ?? apiFailure(WebErrorCode.UNKNOWN)) }}
      <button type="button" class="font-semibold underline" @click="emit('retry')">
        {{ $t('chat.retry') }}
      </button>
      <button type="button" class="text-muted-foreground underline" @click="emit('discard')">
        {{ $t('chat.discard') }}
      </button>
    </span>
  </div>
</template>

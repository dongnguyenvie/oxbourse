<script setup lang="ts">
import { useSafety } from '../composables/use-safety';
import { Ban, EllipsisVertical, Flag } from 'lucide-vue-next';
import type { SafetyTarget } from '../safety-types';
import { computed } from 'vue';
import { useI18n } from '#imports';
import { Button } from '~/shared/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '~/shared/ui/dropdown-menu';

/**
 * The "…" menu with Block and Report (SAF-1, SAF-9) for the full profile,
 * the match page and the chat header. `select` fires before the dialog
 * opens, so a sheet around the menu can close first. The default slot puts
 * extra items above them (the chat's video call switch, CHA-100).
 * Classes and other attrs go to the trigger button: the menu root renders no
 * element of its own, so they would be dropped otherwise.
 */
defineOptions({ inheritAttrs: false });

const props = defineProps<{ target: SafetyTarget }>();
const emit = defineEmits<{ select: [] }>();

const { t } = useI18n();
const safety = useSafety();
const name = computed(() => props.target.name ?? t('safety.someone'));

function choose(kind: 'block' | 'report') {
  emit('select');
  if (kind === 'block') safety.openBlock(props.target);
  else safety.openReport(props.target);
}
</script>

<template>
  <DropdownMenu>
    <DropdownMenuTrigger as-child>
      <Button
        v-bind="$attrs"
        variant="ghost"
        size="icon"
        class="rounded-full"
        :aria-label="$t('safety.menu', { name })"
      >
        <EllipsisVertical class="size-5" />
      </Button>
    </DropdownMenuTrigger>
    <DropdownMenuContent align="end" class="min-w-44">
      <template v-if="$slots.default">
        <slot />
        <DropdownMenuSeparator />
      </template>
      <DropdownMenuItem class="text-destructive focus:text-destructive" @select="choose('report')">
        <Flag class="size-4" />
        {{ $t('safety.report.action', { name }) }}
      </DropdownMenuItem>
      <DropdownMenuItem @select="choose('block')">
        <Ban class="size-4" />
        {{ $t('safety.block.action', { name }) }}
      </DropdownMenuItem>
    </DropdownMenuContent>
  </DropdownMenu>
</template>

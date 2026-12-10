<script setup lang="ts">
import { ref, shallowRef, watch, type ComponentPublicInstance } from 'vue';
import { useMediaQuery } from '@vueuse/core';
import { Sheet, SheetContent, SheetHeader, SheetTitle } from '~/shared/ui/sheet';
import { isCloseSwipe, PHONE_QUERY } from '~/shared/utils/phone-layout';

/**
 * XUI-10, XUI-15: where a trade screen's order form lives. From a tablet up the slot shows inline;
 * on a phone it is hidden on the page and shows in a bottom sheet while `open`. The slot is moved,
 * not mounted twice, so what was typed and the attempt's `Idempotency-Key` survive closing the
 * sheet and turning the phone. The sheet traps focus and closes on Escape, a tap outside, its
 * close button or a swipe down on its header.
 */
defineProps<{ title: string }>();
const open = defineModel<boolean>('open', { default: false });

const phone = useMediaQuery(PHONE_QUERY);
const target = shallowRef<HTMLElement | null>(null);
function setTarget(el: Element | ComponentPublicInstance | null) {
  target.value = el as HTMLElement | null;
}
watch(phone, (isPhone) => {
  if (!isPhone) open.value = false;
});

/** The control that opened the sheet takes the focus back (there is no `SheetTrigger`). */
let opener: HTMLElement | null = null;
watch(open, (isOpen) => {
  if (isOpen) opener = document.activeElement as HTMLElement | null;
});
function restoreFocus(event: Event) {
  event.preventDefault();
  opener?.focus();
}

const startY = ref<number | null>(null);
function onTouchStart(event: TouchEvent) {
  startY.value = event.touches[0]?.clientY ?? null;
}
function onTouchEnd(event: TouchEvent) {
  const end = event.changedTouches[0]?.clientY;
  if (startY.value !== null && end !== undefined && isCloseSwipe(startY.value, end)) open.value = false;
  startY.value = null;
}
</script>

<template>
  <Teleport :to="target ?? 'body'" :disabled="!(phone && target)">
    <div v-show="!phone || target" class="min-w-0" data-testid="trade-order-form">
      <slot />
    </div>
  </Teleport>

  <Sheet v-model:open="open">
    <SheetContent
      side="bottom"
      class="theme-app max-h-[92dvh] gap-0 rounded-t-2xl"
      :aria-describedby="undefined"
      data-testid="trade-order-sheet"
      @close-auto-focus="restoreFocus"
    >
      <div class="touch-none" @touchstart.passive="onTouchStart" @touchend="onTouchEnd">
        <div class="mx-auto mt-2 h-1 w-10 rounded-full bg-border" aria-hidden="true" />
        <SheetHeader class="pt-3 pb-2">
          <SheetTitle>{{ title }}</SheetTitle>
        </SheetHeader>
      </div>
      <div
        :ref="setTarget"
        class="min-h-0 overflow-y-auto overscroll-contain px-2 pb-[calc(1rem+env(safe-area-inset-bottom))]"
      />
    </SheetContent>
  </Sheet>
</template>

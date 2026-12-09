<script setup lang="ts">
import type { PinInputInputProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { PinInputInput, useForwardProps } from 'reka-ui';
import { cn } from '~/shared/utils/cn';

const props = defineProps<PinInputInputProps & { class?: HTMLAttributes['class'] }>();

const delegatedProps = reactiveOmit(props, 'class');

const forwardedProps = useForwardProps(delegatedProps);
</script>

<template>
  <PinInputInput
    data-slot="pin-input-slot"
    v-bind="forwardedProps"
    :class="
      cn(
        'border-input bg-card text-foreground focus:border-ring focus:ring-ring/20 aria-invalid:border-destructive aria-invalid:ring-destructive/20 relative flex h-14.5 w-12 items-center justify-center rounded-[calc(var(--radius)-2px)] border-[1.5px] text-center text-2xl font-extrabold transition-[border-color,box-shadow] outline-none focus:z-10 focus:ring-4 disabled:cursor-not-allowed disabled:opacity-60 theme-admin:h-12 theme-admin:w-11 theme-admin:text-xl',
        props.class,
      )
    "
  />
</template>

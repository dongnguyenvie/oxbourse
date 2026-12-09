<script setup lang="ts">
import type { PrimitiveProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { Primitive } from 'reka-ui';
import { cn } from '~/shared/utils/cn';
import { chipVariants } from '.';

const props = withDefaults(
  defineProps<
    PrimitiveProps & {
      selected?: boolean;
      class?: HTMLAttributes['class'];
    }
  >(),
  {
    as: 'span',
    selected: false,
  },
);
</script>

<template>
  <Primitive
    data-slot="chip"
    :data-selected="selected || undefined"
    :as="as"
    :as-child="asChild"
    :aria-pressed="as === 'button' ? selected : undefined"
    :class="cn(chipVariants({ selected }), props.class)"
  >
    <slot />
  </Primitive>
</template>

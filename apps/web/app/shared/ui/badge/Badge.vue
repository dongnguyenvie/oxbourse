<script setup lang="ts">
import type { PrimitiveProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import type { BadgeVariants } from '.';
import { reactiveOmit } from '@vueuse/core';
import { Primitive } from 'reka-ui';
import { cn } from '~/shared/utils/cn';
import { badgeVariants } from '.';

const props = defineProps<
  PrimitiveProps & {
    variant?: BadgeVariants['variant'];
    /** Hue of a `variant="soft"` pill; ignored by the other variants. */
    tone?: BadgeVariants['tone'];
    class?: HTMLAttributes['class'];
  }
>();

const delegatedProps = reactiveOmit(props, 'class', 'variant', 'tone');
</script>

<template>
  <Primitive
    data-slot="badge"
    :class="cn(badgeVariants({ variant, tone }), props.class)"
    v-bind="delegatedProps"
  >
    <slot />
  </Primitive>
</template>

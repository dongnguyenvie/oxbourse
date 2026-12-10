import type { VariantProps } from 'class-variance-authority';
import { cva } from 'class-variance-authority';

export { default as Chip } from './Chip.vue';

/** Filter chips and tags. `selected` is the gold "on" state. */
export const chipVariants = cva(
  "inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-md border px-3 text-13 font-semibold transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-3.5",
  {
    variants: {
      selected: {
        false: 'border-border bg-secondary text-soft-foreground [button&]:hover:border-primary',
        true: 'border-primary/40 bg-primary/12 text-link',
      },
    },
    defaultVariants: {
      selected: false,
    },
  },
);
export type ChipVariants = VariantProps<typeof chipVariants>;

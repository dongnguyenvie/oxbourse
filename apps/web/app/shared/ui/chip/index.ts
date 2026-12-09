import type { VariantProps } from 'class-variance-authority';
import { cva } from 'class-variance-authority';

export { default as Chip } from './Chip.vue';

/** Pill chips (mockup section 01): interests, filters, "new" tags. `selected` is the plum "on" state. */
export const chipVariants = cva(
  "inline-flex h-7.5 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-full border px-3 text-13 font-semibold transition-colors outline-none focus-visible:ring-[3px] focus-visible:ring-ring/45 disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-3.5",
  {
    variants: {
      selected: {
        false: 'border-border bg-secondary text-soft-foreground [button&]:hover:border-plum-300',
        true: 'border-plum-100 bg-plum-50 text-plum-700 dark:text-plum-300',
      },
    },
    defaultVariants: {
      selected: false,
    },
  },
);
export type ChipVariants = VariantProps<typeof chipVariants>;

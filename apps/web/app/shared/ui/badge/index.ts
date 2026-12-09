import type { VariantProps } from 'class-variance-authority';
import { cva } from 'class-variance-authority';

export { default as Badge } from './Badge.vue';

export const badgeVariants = cva(
  'inline-flex items-center justify-center rounded-full border px-2 py-0.5 text-xs font-medium w-fit whitespace-nowrap shrink-0 [&>svg]:size-3 gap-1 [&>svg]:pointer-events-none focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-[3px] aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive transition-[color,box-shadow] overflow-hidden',
  {
    variants: {
      variant: {
        default: 'border-transparent bg-primary text-primary-foreground [a&]:hover:bg-primary/90',
        secondary: 'border-transparent bg-secondary text-secondary-foreground [a&]:hover:bg-secondary/90',
        destructive:
          'border-transparent bg-destructive text-white [a&]:hover:bg-destructive/90 focus-visible:ring-destructive/20 dark:focus-visible:ring-destructive/40 dark:bg-destructive/60',
        outline: 'text-foreground [a&]:hover:bg-accent [a&]:hover:text-accent-foreground',
        // Soft status pill (mockup section 06): a tinted fill with the AA text
        // shade of the same hue, in both modes. Pick the hue with `tone`.
        soft: 'border-transparent px-2.5 text-2xs font-extrabold',
      },
      tone: {
        danger: '',
        warning: '',
        success: '',
        plum: '',
        muted: '',
      },
    },
    compoundVariants: [
      { variant: 'soft', tone: 'danger', class: 'bg-destructive/12 text-destructive' },
      { variant: 'soft', tone: 'warning', class: 'bg-warning/15 text-warning' },
      { variant: 'soft', tone: 'success', class: 'bg-success/12 text-success' },
      { variant: 'soft', tone: 'plum', class: 'bg-plum-50 text-accent-foreground' },
      { variant: 'soft', tone: 'muted', class: 'bg-secondary text-muted-foreground' },
    ],
    defaultVariants: {
      variant: 'default',
      tone: 'muted',
    },
  },
);
export type BadgeVariants = VariantProps<typeof badgeVariants>;
export type BadgeTone = NonNullable<BadgeVariants['tone']>;
/** Props for a soft status pill kept in a lookup table: spread onto `<Badge>` or a `badgeCell`. */
export type SoftBadge = { variant: 'soft'; tone: BadgeTone; class?: string };

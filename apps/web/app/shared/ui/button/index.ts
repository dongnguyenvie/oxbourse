import type { VariantProps } from 'class-variance-authority';
import { cva } from 'class-variance-authority';

export { default as Button } from './Button.vue';

/**
 * Ember & Plum buttons (mockup section 01–03). Heights come from the scope's
 * control tokens (--control-h*): 48–52px in the member app, denser in admin.
 *
 * - `primary`  brand gradient, the ONE main action of a screen.
 * - `plum`     plum gradient, secondary emphasis.
 * - `outline`  the mockup's "ghost": surface fill, 1.5px border, plum on hover.
 * - `ghost`    borderless, for icon buttons and low-weight actions.
 * - `store`    ink tile for App Store / Google Play and Apple sign-in.
 * - `default`  flat plum, for dense UI (admin, dialogs).
 */
export const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-full text-15 font-bold transition-[transform,box-shadow,background-color,border-color,color,opacity] active:scale-[.98] disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 shrink-0 [&_svg]:shrink-0 outline-none focus-visible:ring-[3px] focus-visible:ring-ring/45 focus-visible:ring-offset-2 focus-visible:ring-offset-background aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive theme-admin:text-sm",
  {
    variants: {
      variant: {
        default: 'bg-primary text-primary-foreground shadow-xs hover:bg-primary/90',
        primary:
          'bg-brand text-white shadow-brand hover:-translate-y-px hover:shadow-[0_14px_30px_-10px_rgb(244_63_115/85%)] active:translate-y-0',
        plum: 'bg-plum text-white shadow-plum hover:-translate-y-px active:translate-y-0',
        destructive:
          'bg-destructive text-destructive-foreground hover:bg-destructive/90 focus-visible:ring-destructive/30',
        outline:
          'border-[1.5px] border-border bg-card text-foreground hover:border-plum-300 dark:hover:border-plum-300',
        secondary: 'bg-secondary text-secondary-foreground hover:bg-secondary/80',
        ghost: 'hover:bg-accent hover:text-accent-foreground dark:hover:bg-accent/70',
        link: 'text-primary underline-offset-4 hover:underline',
        store: 'rounded-[0.875rem] bg-ink text-ink-foreground hover:opacity-90',
      },
      size: {
        default: 'h-(--control-h) px-[1.375rem] has-[>svg]:px-5',
        sm: 'h-(--control-h-sm) gap-1.5 px-4 text-13 has-[>svg]:px-3.5',
        lg: 'h-(--control-h-lg) px-7 text-base has-[>svg]:px-6',
        store: 'h-(--control-h-lg) gap-2.5 px-[1.125rem] text-left',
        icon: 'size-(--control-icon)',
        'icon-sm': 'size-8',
        'icon-lg': 'size-12',
      },
    },
    defaultVariants: {
      variant: 'default',
      size: 'default',
    },
  },
);
export type ButtonVariants = VariantProps<typeof buttonVariants>;

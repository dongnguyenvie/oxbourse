import type { VariantProps } from 'class-variance-authority';
import { cva } from 'class-variance-authority';

export { default as Button } from './Button.vue';

/**
 * Oxbourse buttons. Heights come from the scope's control tokens (--control-h*):
 * 36–48px (44px default touch target) in the member app, denser in admin.
 *
 * - `primary`  gold fill with dark text, the ONE main action of a screen.
 * - `default`  the same gold fill, for dense UI (admin, dialogs).
 * - `buy` / `sell`  market-direction fills (up / down) for order buttons.
 * - `outline`  card fill, 1px border, gold border on hover.
 * - `ghost`    borderless, for icon buttons and low-weight actions.
 * - `store`    ink tile for App Store / Google Play and Apple sign-in.
 */
export const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-md text-sm font-semibold transition-[box-shadow,background-color,border-color,color,opacity] disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg:not([class*='size-'])]:size-4 shrink-0 [&_svg]:shrink-0 outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive theme-admin:text-sm",
  {
    variants: {
      variant: {
        default:
          'bg-primary text-primary-foreground hover:bg-primary-hover disabled:bg-secondary disabled:text-muted-foreground disabled:opacity-100',
        primary:
          'bg-primary text-primary-foreground hover:bg-primary-hover disabled:bg-secondary disabled:text-muted-foreground disabled:opacity-100',
        buy: 'bg-up text-success-foreground hover:bg-up/90',
        sell: 'bg-down text-destructive-foreground hover:bg-down/90',
        destructive:
          'bg-destructive text-destructive-foreground hover:bg-destructive/90 focus-visible:ring-destructive/30',
        outline: 'border border-border bg-card text-foreground hover:border-primary',
        secondary: 'bg-secondary text-secondary-foreground hover:bg-secondary/80',
        ghost: 'hover:bg-accent hover:text-accent-foreground dark:hover:bg-accent/70',
        link: 'text-link underline-offset-4 hover:underline',
        store: 'bg-ink text-ink-foreground hover:opacity-90',
      },
      size: {
        default: 'h-(--control-h) px-5 has-[>svg]:px-4',
        sm: 'h-(--control-h-sm) gap-1.5 px-4 text-13 has-[>svg]:px-3.5',
        lg: 'h-(--control-h-lg) px-6 text-15 has-[>svg]:px-5',
        store: 'h-(--control-h-lg) gap-2.5 px-[1.125rem] text-left',
        icon: 'size-(--control-icon)',
        'icon-sm': 'size-8',
        'icon-lg': 'size-(--control-h-lg)',
      },
    },
    defaultVariants: {
      variant: 'default',
      size: 'default',
    },
  },
);
export type ButtonVariants = VariantProps<typeof buttonVariants>;

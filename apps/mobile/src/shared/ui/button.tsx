import { cva, type VariantProps } from 'class-variance-authority';
import * as React from 'react';
import { Pressable } from 'react-native';
import { GradientFill } from '@/shared/ui/gradient';
import { TextClassContext } from '@/shared/ui/text';
import { cn } from '@/shared/utils/cn';
import { COLORS } from '@/shared/theme/colors';

const buttonVariants = cva(
  'group flex-row items-center justify-center gap-2 rounded-full active:opacity-80 disabled:opacity-50',
  {
    variants: {
      variant: {
        // Gradient CTA: one per screen
        primary: '',
        plum: '',
        default: 'bg-primary',
        destructive: 'bg-danger',
        outline: 'border-[1.5px] border-border bg-card',
        secondary: 'bg-secondary',
        ghost: 'active:bg-accent',
        link: '',
        // Round icon buttons
        success: 'bg-card shadow-lg shadow-black/20',
        danger: 'bg-card shadow-lg shadow-black/20',
      },
      size: {
        default: 'h-12 px-6',
        sm: 'h-[38px] px-4',
        lg: 'h-[52px] px-8',
        icon: 'h-12 w-12',
        action: 'h-16 w-16',
      },
    },
    defaultVariants: { variant: 'default', size: 'default' },
  },
);

const buttonTextVariants = cva('text-[15px] font-bold text-foreground', {
  variants: {
    variant: {
      primary: 'text-white',
      plum: 'text-white',
      default: 'text-primary-foreground',
      destructive: 'text-white',
      outline: 'text-foreground',
      secondary: 'text-secondary-foreground',
      ghost: 'text-primary',
      link: 'text-primary underline',
      success: 'text-success',
      danger: 'text-danger',
    },
    size: { default: '', sm: 'text-[13px]', lg: 'text-base', icon: '', action: '' },
  },
  defaultVariants: { variant: 'default', size: 'default' },
});

type ButtonProps = React.ComponentProps<typeof Pressable> & VariantProps<typeof buttonVariants>;

const GRADIENT_SHADOW = {
  primary: {
    shadowColor: COLORS.rose,
    shadowOpacity: 0.45,
    shadowRadius: 12,
    shadowOffset: { width: 0, height: 8 },
    elevation: 6,
  },
  plum: {
    shadowColor: COLORS.plum,
    shadowOpacity: 0.4,
    shadowRadius: 12,
    shadowOffset: { width: 0, height: 8 },
    elevation: 6,
  },
} as const;

function Button({ className, variant, size, children, style, ...props }: ButtonProps) {
  const gradient = variant === 'primary' || variant === 'plum' ? variant : null;
  return (
    <TextClassContext.Provider value={buttonTextVariants({ variant, size })}>
      <Pressable
        className={cn(props.disabled && 'opacity-50', buttonVariants({ variant, size }), className)}
        role="button"
        style={(state) => [
          gradient && !props.disabled ? GRADIENT_SHADOW[gradient] : null,
          typeof style === 'function' ? style(state) : style,
        ]}
        {...props}
      >
        {(state) => (
          <>
            {gradient ? <GradientFill kind={gradient === 'plum' ? 'plum' : 'brand'} /> : null}
            {typeof children === 'function' ? children(state) : children}
          </>
        )}
      </Pressable>
    </TextClassContext.Provider>
  );
}

export { Button, buttonTextVariants, buttonVariants };
export type { ButtonProps };

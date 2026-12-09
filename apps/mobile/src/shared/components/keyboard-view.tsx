import type { ComponentProps } from 'react';
import { KeyboardAvoidingView } from 'react-native-keyboard-controller';
import { cn } from '@/shared/utils/cn';

/**
 * The one keyboard-avoiding container (ENG-341): react-native-keyboard-controller's view with
 * `padding` on both platforms (the root layout mounts `KeyboardProvider`), so iOS and Android
 * lift a form or composer the same way. `className` defaults to `flex-1`.
 */
export function KeyboardView({
  className,
  ...props
}: Omit<ComponentProps<typeof KeyboardAvoidingView>, 'behavior'>) {
  return <KeyboardAvoidingView behavior="padding" className={cn('flex-1', className)} {...props} />;
}

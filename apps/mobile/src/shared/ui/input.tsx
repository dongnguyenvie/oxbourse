import { useState } from 'react';
import { TextInput, type TextInputProps } from 'react-native';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { cn } from '@/shared/utils/cn';

/** 52px field, 14px radius; primary border and soft ring while focused. */
function Input({
  className,
  placeholderClassName,
  onFocus,
  onBlur,
  ...props
}: TextInputProps & { placeholderClassName?: string }) {
  const [focused, setFocused] = useState(false);
  const colors = useThemeColors();
  return (
    <TextInput
      className={cn(
        'h-[52px] w-full rounded-md border-[1.5px] border-input bg-card px-4 font-medium text-[15px] text-foreground',
        focused && 'border-primary',
        props.editable === false && 'opacity-50',
        className,
      )}
      placeholderClassName={cn('text-muted-foreground', placeholderClassName)}
      style={
        focused
          ? {
              shadowColor: colors.primary,
              shadowOpacity: 0.25,
              shadowRadius: 4,
              shadowOffset: { width: 0, height: 0 },
            }
          : undefined
      }
      onFocus={(e) => {
        setFocused(true);
        onFocus?.(e);
      }}
      onBlur={(e) => {
        setFocused(false);
        onBlur?.(e);
      }}
      {...props}
    />
  );
}

export { Input };

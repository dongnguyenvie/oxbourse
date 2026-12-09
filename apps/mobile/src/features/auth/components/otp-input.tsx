import { useRef, useState, type ComponentRef } from 'react';
import { Platform, Pressable, TextInput, View } from 'react-native';
import { Text } from '@/shared/ui/text';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { cn } from '@/shared/utils/cn';

/** Six large digit boxes over one hidden input, so SMS / e-mail autofill and paste keep working. */
export function OtpInput({
  value,
  onChangeText,
  length = 6,
  editable = true,
  autoFocus,
}: {
  value: string;
  onChangeText: (text: string) => void;
  length?: number;
  editable?: boolean;
  autoFocus?: boolean;
}) {
  const ref = useRef<ComponentRef<typeof TextInput>>(null);
  const [focused, setFocused] = useState(false);
  const colors = useThemeColors();
  const active = Math.min(value.length, length - 1);

  return (
    <Pressable onPress={() => ref.current?.focus()} className={cn('self-center', !editable && 'opacity-50')}>
      <View className="flex-row justify-center gap-2.5">
        {Array.from({ length }, (_, i) => {
          const current = focused && editable && i === active;
          return (
            <View
              key={i}
              className={cn(
                'h-[58px] w-12 items-center justify-center rounded-md border-[1.5px] border-input bg-card',
                current && 'border-primary',
              )}
              style={
                current
                  ? {
                      shadowColor: colors.primary,
                      shadowOpacity: 0.25,
                      shadowRadius: 4,
                      shadowOffset: { width: 0, height: 0 },
                    }
                  : undefined
              }
            >
              <Text className="text-2xl font-extrabold">{value[i] ?? ''}</Text>
            </View>
          );
        })}
      </View>
      <TextInput
        ref={ref}
        value={value}
        onChangeText={onChangeText}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
        keyboardType="number-pad"
        textContentType="oneTimeCode"
        autoComplete={Platform.OS === 'android' ? 'sms-otp' : 'one-time-code'}
        maxLength={length}
        autoFocus={autoFocus}
        editable={editable}
        caretHidden
        className="absolute inset-0 opacity-0"
      />
    </Pressable>
  );
}

import { ChevronDown } from 'lucide-react-native';
import { useState } from 'react';
import { Pressable, View } from 'react-native';
import { Input } from '@/shared/ui/input';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { Text } from '@/shared/ui/text';

interface PhoneCountry {
  code: string;
  dialCode: string;
}

/** ACC-160: national digits only; a leading `+` means the member typed an international number. */
export function nationalDigits(value: string): string {
  const trimmed = value.trim();
  return (trimmed.startsWith('+') ? '+' : '') + trimmed.replace(/\D/g, '');
}

interface Props {
  countries: PhoneCountry[];
  country: PhoneCountry;
  onCountry: (country: PhoneCountry) => void;
  value: string;
  onValue: (value: string) => void;
  placeholder: string;
  onSubmit?: () => void;
}

/** Country picker (allowed countries only) next to the national-number field. */
export function PhoneField({ countries, country, onCountry, value, onValue, placeholder, onSubmit }: Props) {
  const [open, setOpen] = useState(false);
  const colors = useThemeColors();
  return (
    <View className="gap-2">
      <View className="flex-row items-center gap-2">
        <Pressable
          className="h-12 flex-row items-center gap-1 rounded-lg border border-input px-3"
          onPress={() => setOpen((v) => !v)}
          disabled={countries.length < 2}
          aria-label={country.code}
        >
          <Text className="font-semibold">{`${country.code} +${country.dialCode}`}</Text>
          {countries.length > 1 ? <ChevronDown size={16} color={colors.ink} /> : null}
        </Pressable>
        <Input
          className="flex-1"
          value={value}
          onChangeText={onValue}
          placeholder={placeholder}
          keyboardType="phone-pad"
          textContentType="telephoneNumber"
          autoComplete="tel"
          autoFocus
          returnKeyType="send"
          onSubmitEditing={onSubmit}
        />
      </View>
      {open ? (
        <View className="rounded-lg border border-input">
          {countries.map((item) => (
            <Pressable
              key={item.code}
              className="px-3 py-3"
              onPress={() => {
                onCountry(item);
                setOpen(false);
              }}
            >
              <Text>{`${item.code} +${item.dialCode}`}</Text>
            </Pressable>
          ))}
        </View>
      ) : null}
    </View>
  );
}

import { useRouter } from 'expo-router';
import { ArrowLeft } from 'lucide-react-native';
import { useState } from 'react';
import { ActivityIndicator, Pressable, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { KeyboardView } from '@/shared/components/keyboard-view';
import { Button } from '@/shared/ui/button';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { Text } from '@/shared/ui/text';
import { nationalDigits, PhoneField } from '../components/phone-field';
import { usePhoneCountries } from '../hooks/use-phone-countries';
import { useRequestPhoneOtp } from '../hooks/use-request-phone-otp';
import { errorMessage } from '@/core/api';
import { routes } from '@/core/navigation/routes';
import { COLORS } from '@/shared/theme/colors';

/** ACC-160: country picker + national number → `requestPhoneOtp` → the code screen. */
export function PhoneSignInScreen() {
  const { t } = useTranslation();
  const colors = useThemeColors();
  const router = useRouter();
  const countries = usePhoneCountries();
  const [picked, setPicked] = useState<string | null>(null);
  const [value, setValue] = useState('');
  const [error, setError] = useState<string | null>(null);
  const { requestPhoneOtp, pending } = useRequestPhoneOtp();
  const country = countries.find((c) => c.code === picked) ?? countries[0];
  const phone = nationalDigits(value);

  async function submit() {
    if (phone.replace(/\D/g, '').length < 6) {
      setError(t('auth.errors.INVALID_PHONE'));
      return;
    }
    setError(null);
    const result = await requestPhoneOtp(phone, country.code);
    if (!result.ok) {
      setError(errorMessage(t, 'auth', result.error));
      return;
    }
    router.push(
      routes.code({
        phone,
        country: country.code,
        label: phone.startsWith('+') ? phone : `+${country.dialCode} ${phone}`,
        e164: result.value.e164,
        challengeId: result.value.challengeId,
        resendAvailableAt: result.value.resendAvailableAt,
      }),
    );
  }

  return (
    <SafeAreaView className="flex-1 bg-background">
      <KeyboardView>
        <View className="flex-1 gap-6 px-6 pt-2">
          <Pressable
            className="size-10 justify-center"
            onPress={() => router.back()}
            aria-label={t('common.back')}
          >
            <ArrowLeft size={24} color={colors.ink} />
          </Pressable>
          <View className="gap-2">
            <Text className="font-display text-3xl">{t('auth.phone.title')}</Text>
            <Text className="text-muted-foreground">{t('auth.phone.subtitle')}</Text>
          </View>
          <PhoneField
            countries={countries}
            country={country}
            onCountry={(c) => setPicked(c.code)}
            value={value}
            onValue={setValue}
            placeholder={t('auth.phone.placeholder')}
            onSubmit={submit}
          />
          {error ? <Text className="text-danger">{error}</Text> : null}
        </View>
        <View className="px-6 pb-6">
          <Button variant="primary" size="lg" disabled={pending || phone.length === 0} onPress={submit}>
            {pending ? <ActivityIndicator color={COLORS.white} /> : null}
            <Text>{t('common.sendCode')}</Text>
          </Button>
        </View>
      </KeyboardView>
    </SafeAreaView>
  );
}

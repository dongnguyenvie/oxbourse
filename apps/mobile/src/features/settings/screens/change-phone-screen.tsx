import { useRouter } from 'expo-router';
import { useEffect, useState } from 'react';
import { ActivityIndicator, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { type Locale, OTP } from '@repo/core';
import { Button } from '@/shared/ui/button';
import { OtpInput } from '@/features/auth';
import { Text } from '@/shared/ui/text';
import { nationalDigits, PhoneField, usePhoneCountries } from '@/features/auth';
import { usePhoneChange } from '../hooks/use-phone-change';
import { useSettingsMe } from '../hooks/use-settings-me';
import { errorMessage } from '@/core/api';
import { COLORS } from '@/shared/theme/colors';

const CODE_LENGTH = OTP.codeLength;

/** ACC-157, ACC-158: link or change the phone number; the code goes to the new number. */
export function ChangePhoneScreen() {
  const { t, i18n } = useTranslation();
  const router = useRouter();
  const { phone: current } = useSettingsMe();
  const { request, confirm, pending } = usePhoneChange();
  const countries = usePhoneCountries();
  const [picked, setPicked] = useState<string | null>(null);
  const [value, setValue] = useState('');
  const [code, setCode] = useState('');
  const [sent, setSent] = useState(false);
  const [resendAt, setResendAt] = useState(0);
  const [now, setNow] = useState(Date.now());
  const [error, setError] = useState<string | null>(null);
  const country = countries.find((c) => c.code === picked) ?? countries[0];
  const phone = nationalDigits(value);

  useEffect(() => {
    if (!sent) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [sent]);

  async function send() {
    setError(null);
    if (phone.replace(/\D/g, '').length < 6) return setError(t('auth.errors.INVALID_PHONE'));
    const result = await request(phone, country.code, i18n.language as Locale);
    if (!result.ok) return setError(errorMessage(t, ['settings', 'auth'], result.error));
    setSent(true);
    setCode('');
    setResendAt(new Date(result.value.resendAvailableAt).getTime());
    setNow(Date.now());
  }

  async function submit(digits: string) {
    setError(null);
    const result = await confirm(digits);
    if (!result.ok) return setError(errorMessage(t, ['settings', 'auth'], result.error));
    router.back();
  }

  const wait = Math.max(0, Math.ceil((resendAt - now) / 1000));
  const label = phone.startsWith('+') ? phone : `+${country.dialCode} ${phone}`;

  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-4 p-5"
      keyboardShouldPersistTaps="handled"
    >
      {!sent ? (
        <>
          <Text className="text-muted-foreground">
            {current ? t('settings.phone.current', { phone: current }) : t('settings.phone.none')}
          </Text>
          <PhoneField
            countries={countries}
            country={country}
            onCountry={(c) => setPicked(c.code)}
            value={value}
            onValue={setValue}
            placeholder={t('auth.phone.placeholder')}
            onSubmit={() => void send()}
          />
          <Text className="text-sm text-muted-foreground">{t('settings.phone.hint')}</Text>
          {error ? <Text className="text-sm text-danger">{error}</Text> : null}
          <Button onPress={() => void send()} disabled={pending || !phone}>
            {pending ? <ActivityIndicator color={COLORS.white} /> : <Text>{t('common.sendCode')}</Text>}
          </Button>
        </>
      ) : (
        <>
          <Text className="text-muted-foreground">{t('auth.code.subtitlePhone', { phone: label })}</Text>
          <OtpInput
            value={code}
            onChangeText={(text) => {
              const digits = text.replace(/\D/g, '').slice(0, CODE_LENGTH);
              setCode(digits);
              if (digits.length === CODE_LENGTH) void submit(digits);
            }}
            autoFocus
          />
          {error ? <Text className="text-sm text-danger">{error}</Text> : null}
          <Button
            variant="primary"
            onPress={() => void submit(code)}
            disabled={pending || code.length !== CODE_LENGTH}
          >
            {pending ? <ActivityIndicator color={COLORS.white} /> : <Text>{t('common.confirm')}</Text>}
          </Button>
          <View className="items-center">
            <Button variant="ghost" onPress={() => void send()} disabled={pending || wait > 0}>
              <Text>{wait > 0 ? t('auth.code.resendIn', { seconds: wait }) : t('auth.code.resend')}</Text>
            </Button>
            <Button variant="ghost" onPress={() => setSent(false)}>
              <Text>{t('settings.phone.another')}</Text>
            </Button>
          </View>
        </>
      )}
    </ScrollView>
  );
}

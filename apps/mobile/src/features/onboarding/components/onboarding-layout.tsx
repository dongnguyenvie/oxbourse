import type { ReactNode } from 'react';
import { ActivityIndicator, ScrollView, View } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { KeyboardView } from '@/shared/components/keyboard-view';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { COLORS } from '@/shared/theme/colors';

type Props = {
  title: string;
  subtitle?: string;
  /** Primary button at the bottom. */
  action: { label: string; onPress: () => void; disabled?: boolean; loading?: boolean };
  /** Shown under the content, above the button. */
  error?: string | null;
  /** Extra controls under the primary button (e.g. sign out on the first step). */
  footer?: ReactNode;
  children: ReactNode;
};

/** Title, content and the continue button of the onboarding screen. */
export function OnboardingLayout({ title, subtitle, action, error, footer, children }: Props) {
  return (
    <SafeAreaView className="flex-1 bg-background">
      <KeyboardView>
        <ScrollView
          className="flex-1"
          contentContainerClassName="gap-6 px-6 pb-6 pt-12"
          keyboardShouldPersistTaps="handled"
        >
          <View className="gap-2">
            <Text className="font-display text-3xl">{title}</Text>
            {subtitle ? <Text className="text-muted-foreground">{subtitle}</Text> : null}
          </View>
          {children}
        </ScrollView>
        <View className="gap-2 px-6 pb-6 pt-2">
          {error ? <Text className="text-danger">{error}</Text> : null}
          <Button
            variant="primary"
            size="lg"
            disabled={action.disabled || action.loading}
            onPress={action.onPress}
          >
            {action.loading ? <ActivityIndicator color={COLORS.white} /> : null}
            <Text>{action.label}</Text>
          </Button>
          {footer}
        </View>
      </KeyboardView>
    </SafeAreaView>
  );
}

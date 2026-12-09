import { REPORT_DETAILS_MAX, ReportReason } from '@repo/core';
import { ChevronLeft, ChevronRight, CircleCheckBig, X } from 'lucide-react-native';
import { useEffect, useState } from 'react';
import { ActivityIndicator, Modal, Pressable, ScrollView, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { SafeAreaView } from 'react-native-safe-area-context';
import { KeyboardView } from '@/shared/components/keyboard-view';
import { Button } from '@/shared/ui/button';
import { Input } from '@/shared/ui/input';
import { Text } from '@/shared/ui/text';
import { openLegal } from '@/features/legal';

import { errorMessage } from '@/core/api';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { REPORT_REASONS } from '../reasons';
import type { SafetyTarget } from '../types';
import { useReportUser } from '../hooks/use-report-user';
import { COLORS } from '@/shared/theme/colors';

type Step = 'reason' | 'details' | 'done';

/**
 * The report flow (SAF-9..14): reason → optional note (required for "Something else")
 * → "Thanks, we'll review this", which also says the member is blocked (SAF-10).
 * `onClose` without a report; `onReported` once the confirmation is closed.
 */
export function ReportSheet({
  target,
  onClose,
  onReported,
}: {
  target: SafetyTarget | null;
  onClose: () => void;
  onReported: (target: SafetyTarget) => void;
}) {
  const colors = useThemeColors();
  const { t } = useTranslation();
  const { report, pending } = useReportUser();
  const [step, setStep] = useState<Step>('reason');
  const [reason, setReason] = useState<ReportReason | null>(null);
  const [details, setDetails] = useState('');
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!target) return;
    setStep('reason');
    setReason(null);
    setDetails('');
    setError(null);
  }, [target?.userId]);

  const name = target?.name ?? '';
  const needsNote = reason === ReportReason.OTHER && !details.trim();

  function close() {
    if (pending) return;
    if (step === 'done' && target) onReported(target);
    else onClose();
  }

  async function submit() {
    if (!target || !reason || needsNote) return;
    setError(null);
    const result = await report(target, reason, details);
    if (!result.ok) return setError(errorMessage(t, 'safety', result.error));
    setStep('done');
  }

  let body;
  if (step === 'reason') {
    body = (
      <ScrollView contentContainerClassName="px-5 pb-10">
        <Text className="mb-1 text-2xl font-bold">{t('safety.report.title', { name })}</Text>
        <Text className="mb-4 text-muted-foreground">{t('safety.report.reasonPrompt')}</Text>
        {REPORT_REASONS.map((key) => (
          <Pressable
            key={key}
            className="min-h-14 flex-row items-center gap-3 border-b border-border py-3 active:opacity-70"
            onPress={() => {
              setReason(key);
              setError(null);
              setStep('details');
            }}
            role="button"
          >
            <Text className="flex-1 text-base">{t(`safety.reasons.${key}`)}</Text>
            <ChevronRight size={18} color={colors.muted} />
          </Pressable>
        ))}
        <Pressable
          className="mt-6 items-center py-2 active:opacity-70"
          onPress={() => {
            // APP-12: the in-app page opens on the app stack, behind this sheet, so the sheet closes first.
            close();
            openLegal('community-guidelines');
          }}
          role="link"
        >
          <Text className="text-sm text-primary underline">{t('safety.guidelines')}</Text>
        </Pressable>
      </ScrollView>
    );
  } else if (step === 'details') {
    body = (
      <KeyboardView>
        <ScrollView contentContainerClassName="gap-4 px-5 pb-10" keyboardShouldPersistTaps="handled">
          <Text className="text-2xl font-bold">{reason ? t(`safety.reasons.${reason}`) : ''}</Text>
          <Text className="text-muted-foreground">
            {t(
              reason === ReportReason.OTHER ? 'safety.report.detailsRequired' : 'safety.report.detailsPrompt',
            )}
          </Text>
          <Input
            className="h-auto min-h-32 py-3"
            placeholder={t('safety.report.detailsPlaceholder')}
            value={details}
            onChangeText={setDetails}
            maxLength={REPORT_DETAILS_MAX}
            multiline
            textAlignVertical="top"
            aria-label={t('safety.report.detailsPlaceholder')}
          />
          <Text className="self-end text-xs text-muted-foreground">
            {details.length}/{REPORT_DETAILS_MAX}
          </Text>
          <Text className="text-sm text-muted-foreground">{t('safety.report.alsoBlocks', { name })}</Text>
          {error ? <Text className="text-sm text-destructive">{error}</Text> : null}
          <Button onPress={() => void submit()} disabled={pending || needsNote}>
            {pending ? <ActivityIndicator color={COLORS.white} /> : <Text>{t('safety.report.submit')}</Text>}
          </Button>
        </ScrollView>
      </KeyboardView>
    );
  } else {
    body = (
      <View className="flex-1 items-center justify-center gap-4 px-8">
        <CircleCheckBig size={56} color={colors.primary} />
        <Text className="text-center text-2xl font-bold">{t('safety.report.doneTitle')}</Text>
        <Text className="text-center text-muted-foreground">{t('safety.report.doneBody', { name })}</Text>
        <Button className="mt-4 self-stretch" onPress={close}>
          <Text>{t('common.done')}</Text>
        </Button>
      </View>
    );
  }

  return (
    <Modal
      visible={target !== null}
      animationType="slide"
      presentationStyle="pageSheet"
      onRequestClose={close}
    >
      <SafeAreaView className="flex-1 bg-background" edges={['bottom']}>
        <View className="h-14 flex-row items-center justify-between px-3">
          {step === 'details' ? (
            <Pressable
              className="size-10 items-center justify-center"
              onPress={() => setStep('reason')}
              hitSlop={8}
              aria-label={t('common.back')}
              disabled={pending}
            >
              <ChevronLeft size={26} color={colors.primary} />
            </Pressable>
          ) : (
            <View className="size-10" />
          )}
          {step !== 'done' ? (
            <Pressable
              className="size-10 items-center justify-center"
              onPress={close}
              hitSlop={8}
              aria-label={t('common.close')}
              disabled={pending}
            >
              <X size={22} color={colors.ink} />
            </Pressable>
          ) : null}
        </View>
        {body}
      </SafeAreaView>
    </Modal>
  );
}

import { RefreshCw } from 'lucide-react-native';
import type { ReactNode } from 'react';
import { View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';
import { errorMessage, internalError, type ApiError } from '@/core/api';
import { cn } from '@/shared/utils/cn';

type Props = {
  /** The failure (`readApiError`). Without one the title stands alone; without a title either, `errors.unknown` shows. */
  error?: ApiError | null;
  /** Message namespace(s) for `errorMessage`; null reads only the shared messages. */
  ns?: string | readonly string[] | null;
  /** What could not load; the feature key above the reason (ENG-363). */
  title?: string;
  onRetry: () => void;
  className?: string;
  children?: ReactNode;
};

/**
 * A load that failed with nothing to show instead (ENG-363): the optional title, the reason
 * from `errorMessage` and one retry. Screens never draw their own.
 */
export function LoadError({ error, ns = null, title, onRetry, className, children }: Props) {
  const { t } = useTranslation();
  return (
    <View className={cn('items-center justify-center gap-3 px-8 py-6', className)}>
      {title ? <Text className="text-center font-semibold">{title}</Text> : null}
      {error || !title ? (
        <Text className="text-center text-muted-foreground">
          {errorMessage(t, ns, error ?? internalError())}
        </Text>
      ) : null}
      <Button variant="outline" size="sm" onPress={onRetry}>
        <RefreshCw size={16} />
        <Text>{t('common.retry')}</Text>
      </Button>
      {children}
    </View>
  );
}

/** A refetch or next page failed under rows still on screen (ENG-100): one line with a retry. */
export function InlineError({ error, ns = null, onRetry, className }: Omit<Props, 'title' | 'children'>) {
  const { t } = useTranslation();
  return (
    <View className={cn('flex-row items-center gap-3 px-5 py-2', className)}>
      <Text className="flex-1 text-sm text-danger">{errorMessage(t, ns, error ?? internalError())}</Text>
      <Button variant="ghost" size="sm" onPress={onRetry}>
        <Text>{t('common.retry')}</Text>
      </Button>
    </View>
  );
}

import { View, type ViewProps } from 'react-native';
import { cn } from '@/shared/utils/cn';

function Skeleton({ className, ...props }: ViewProps) {
  return <View className={cn('animate-pulse rounded-md bg-muted', className)} {...props} />;
}

export { Skeleton };

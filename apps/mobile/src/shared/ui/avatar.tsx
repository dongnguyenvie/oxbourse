import { Image } from 'expo-image';
import { User } from 'lucide-react-native';
import { View } from 'react-native';
import { useThemeColors } from '@/shared/theme/use-theme-colors';

/** A round photo; `online` adds the green online dot at the bottom right. */
export function Avatar({
  url,
  size,
  online,
}: {
  url?: string | null;
  size: number;
  online?: boolean | null;
}) {
  const colors = useThemeColors();
  return (
    <View style={{ width: size, height: size }}>
      <View className="flex-1 items-center justify-center overflow-hidden rounded-full bg-muted">
        {url ? (
          <Image
            source={{ uri: url }}
            style={{ width: '100%', height: '100%' }}
            contentFit="cover"
            transition={150}
          />
        ) : (
          <User size={size / 2.2} color={colors.muted} />
        )}
      </View>
      {online ? (
        <View className="absolute bottom-px right-px size-3 rounded-full border-2 border-background bg-success" />
      ) : null}
    </View>
  );
}

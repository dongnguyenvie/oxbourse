import { useEffect } from 'react';
import { View } from 'react-native';
import { useTranslation } from 'react-i18next';
import Animated, {
  useAnimatedStyle,
  useSharedValue,
  withDelay,
  withRepeat,
  withSequence,
  withTiming,
} from 'react-native-reanimated';

function Dot({ delay }: { delay: number }) {
  const lift = useSharedValue(0);
  useEffect(() => {
    lift.value = withDelay(
      delay,
      withRepeat(withSequence(withTiming(-4, { duration: 300 }), withTiming(0, { duration: 300 })), -1),
    );
  }, []);
  const style = useAnimatedStyle(() => ({ transform: [{ translateY: lift.value }] }));
  return <Animated.View className="size-[7px] rounded-full bg-muted-foreground" style={style} />;
}

/** The other member is typing (CHA-19): three bouncing dots in a bubble on their side. */
export function TypingDots() {
  const { t } = useTranslation();
  return (
    <View className="items-start px-3.5 py-1" aria-label={t('chat.typing')}>
      <View className="flex-row gap-1 rounded-[20px] rounded-bl-md border border-border bg-card px-3.5 py-3">
        <Dot delay={0} />
        <Dot delay={150} />
        <Dot delay={300} />
      </View>
    </View>
  );
}

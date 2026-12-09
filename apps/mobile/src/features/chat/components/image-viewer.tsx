import { Image } from 'expo-image';
import { X } from 'lucide-react-native';
import { useEffect, useMemo } from 'react';
import { Modal, Pressable, useWindowDimensions, View } from 'react-native';
import { useTranslation } from 'react-i18next';
import { Gesture, GestureDetector, GestureHandlerRootView } from 'react-native-gesture-handler';
import Animated, { useAnimatedStyle, useSharedValue, withTiming } from 'react-native-reanimated';
import { SafeAreaView } from 'react-native-safe-area-context';
import { scheduleOnRN } from 'react-native-worklets';
import { COLORS } from '@/shared/theme/colors';

const MAX_SCALE = 4;
/** Double tap zooms to this around the tapped point, and back. */
const DOUBLE_TAP_SCALE = 2.5;

/**
 * A chat photo full screen on black (CHA-7). Pinch to zoom around the fingers, drag while
 * zoomed, double tap to zoom in and out; a tap while not zoomed or the close button leaves.
 */
export function ImageViewer({ url, onClose }: { url: string | null; onClose: () => void }) {
  const { t } = useTranslation();
  const { width, height } = useWindowDimensions();
  const scale = useSharedValue(1);
  const x = useSharedValue(0);
  const y = useSharedValue(0);
  const start = useSharedValue({ scale: 1, x: 0, y: 0, focalX: 0, focalY: 0 });

  useEffect(() => {
    scale.value = 1;
    x.value = 0;
    y.value = 0;
  }, [url]);

  const gesture = useMemo(() => {
    /** Keeps the zoomed photo covering the screen; back to fit once at 1x. */
    const settle = () => {
      'worklet';
      if (scale.value <= 1) {
        scale.value = withTiming(1);
        x.value = withTiming(0);
        y.value = withTiming(0);
        return;
      }
      const maxX = (width * (scale.value - 1)) / 2;
      const maxY = (height * (scale.value - 1)) / 2;
      x.value = withTiming(Math.min(maxX, Math.max(-maxX, x.value)));
      y.value = withTiming(Math.min(maxY, Math.max(-maxY, y.value)));
    };

    const pinch = Gesture.Pinch()
      .onStart((event) => {
        start.value = {
          scale: scale.value,
          x: x.value,
          y: y.value,
          focalX: event.focalX - width / 2,
          focalY: event.focalY - height / 2,
        };
      })
      .onUpdate((event) => {
        const s = start.value;
        const next = Math.min(MAX_SCALE, Math.max(0.8, s.scale * event.scale));
        const k = next / s.scale;
        // The point under the fingers stays under the fingers.
        scale.value = next;
        x.value = s.focalX - (s.focalX - s.x) * k;
        y.value = s.focalY - (s.focalY - s.y) * k;
      })
      .onEnd(settle);

    const pan = Gesture.Pan()
      .averageTouches(true)
      .onStart(() => {
        start.value = { ...start.value, x: x.value, y: y.value };
      })
      .onUpdate((event) => {
        if (scale.value <= 1) return;
        x.value = start.value.x + event.translationX;
        y.value = start.value.y + event.translationY;
      })
      .onEnd(settle);

    const doubleTap = Gesture.Tap()
      .numberOfTaps(2)
      .onEnd((event) => {
        if (scale.value > 1) {
          scale.value = withTiming(1);
          x.value = withTiming(0);
          y.value = withTiming(0);
          return;
        }
        const fx = event.x - width / 2;
        const fy = event.y - height / 2;
        const maxX = (width * (DOUBLE_TAP_SCALE - 1)) / 2;
        const maxY = (height * (DOUBLE_TAP_SCALE - 1)) / 2;
        scale.value = withTiming(DOUBLE_TAP_SCALE);
        x.value = withTiming(Math.min(maxX, Math.max(-maxX, -fx * (DOUBLE_TAP_SCALE - 1))));
        y.value = withTiming(Math.min(maxY, Math.max(-maxY, -fy * (DOUBLE_TAP_SCALE - 1))));
      });

    const tap = Gesture.Tap().onEnd(() => {
      if (scale.value <= 1) scheduleOnRN(onClose);
    });

    return Gesture.Race(Gesture.Simultaneous(pinch, pan), Gesture.Exclusive(doubleTap, tap));
  }, [width, height, onClose]);

  const photoStyle = useAnimatedStyle(() => ({
    transform: [{ translateX: x.value }, { translateY: y.value }, { scale: scale.value }],
  }));

  return (
    <Modal visible={url !== null} animationType="fade" onRequestClose={onClose} statusBarTranslucent>
      {/* A Modal is its own native root: gestures need their own root view inside it. */}
      <GestureHandlerRootView style={{ flex: 1 }}>
        <View className="flex-1 bg-black" aria-label={t('chat.zoomPhoto')}>
          <GestureDetector gesture={gesture}>
            <Animated.View style={[{ flex: 1 }, photoStyle]}>
              {url ? <Image source={{ uri: url }} style={{ flex: 1 }} contentFit="contain" /> : null}
            </Animated.View>
          </GestureDetector>
          <SafeAreaView className="absolute right-0 top-0" edges={['top']}>
            <Pressable
              className="m-4 size-10 items-center justify-center rounded-full bg-white/20"
              onPress={onClose}
              hitSlop={8}
              aria-label={t('chat.closePhoto')}
            >
              <X size={22} color={COLORS.white} />
            </Pressable>
          </SafeAreaView>
        </View>
      </GestureHandlerRootView>
    </Modal>
  );
}

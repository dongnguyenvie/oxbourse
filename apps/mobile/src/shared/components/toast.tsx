import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import Animated, { FadeInUp, FadeOutUp } from 'react-native-reanimated';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { Text } from '@/shared/ui/text';

const SHOW_MS = 3000;

type ToastApi = { show: (text: string) => void };

const ToastContext = createContext<ToastApi | null>(null);

/** One short message at a time at the top of the app; mounted once in the root layout (ENG-105). */
export function ToastProvider({ children }: { children: ReactNode }) {
  const insets = useSafeAreaInsets();
  const [message, setMessage] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const show = useCallback((text: string) => {
    if (!text.trim()) return;
    if (timer.current) clearTimeout(timer.current);
    setMessage(text);
    timer.current = setTimeout(() => setMessage(null), SHOW_MS);
  }, []);
  useEffect(() => () => void (timer.current && clearTimeout(timer.current)), []);
  const api = useRef<ToastApi>({ show }).current;
  return (
    <ToastContext.Provider value={api}>
      {children}
      {message ? (
        <Animated.View
          entering={FadeInUp}
          exiting={FadeOutUp}
          pointerEvents="none"
          style={{ top: insets.top + 8 }}
          className="absolute inset-x-6 z-50 items-center rounded-full bg-ink px-4 py-3 shadow-lg shadow-black/30"
        >
          <Text className="text-center text-white">{message}</Text>
        </Animated.View>
      ) : null}
    </ToastContext.Provider>
  );
}

/** `toast.show(text)`: transient feedback and errors that are not about one field. */
export function useToast(): ToastApi {
  const api = useContext(ToastContext);
  if (!api) throw new Error('useToast needs <ToastProvider> (root layout)');
  return api;
}

import { Linking } from 'react-native';
import { ignoreError } from '@/core/observability';

/** Opens the store page the API sent (`storeUrl`); a missing or broken URL does nothing. */
export function openStore(storeUrl: string | null) {
  if (storeUrl) void Linking.openURL(storeUrl).catch(ignoreError('no app handles the store link'));
}

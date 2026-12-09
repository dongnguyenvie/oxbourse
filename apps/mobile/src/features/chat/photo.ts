import * as ImagePicker from 'expo-image-picker';
import { prepareImage, type LocalImage } from '@/shared/utils/image';

/** CHA-7: the API keeps the longer edge at 1600 px; the app resizes before upload. */
const LONG_EDGE_PX = 1600;

/** One image from the library; null when cancelled. */
export async function pickChatPhoto(): Promise<LocalImage | null> {
  const result = await ImagePicker.launchImageLibraryAsync({
    mediaTypes: ['images'],
    quality: 1,
    exif: false,
  });
  if (result.canceled || !result.assets[0]) return null;
  const { uri, width, height } = result.assets[0];
  return { uri, width, height };
}

/** Resizes to 1600 px on the long edge (never up) and re-encodes as JPEG 0.8, which drops EXIF and GPS (CHA-7). */
export function prepareChatPhoto(image: LocalImage): Promise<LocalImage> {
  return prepareImage(image, { maxSide: LONG_EDGE_PX });
}

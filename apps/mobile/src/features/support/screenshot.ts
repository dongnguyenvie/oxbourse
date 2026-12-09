import * as ImagePicker from 'expo-image-picker';
import { prepareImage, type LocalImage } from '@/shared/utils/image';

/** APP-20b: the API takes up to `SUPPORT_SCREENSHOT_MAX_BYTES` (5 MB); 1600 px JPEG 0.8 stays well under and keeps text readable. */
const LONG_EDGE_PX = 1600;

/** One image from the library, resized and re-encoded as JPEG (drops EXIF); null when cancelled. */
export async function pickScreenshot(): Promise<LocalImage | null> {
  const result = await ImagePicker.launchImageLibraryAsync({
    mediaTypes: ['images'],
    quality: 1,
    exif: false,
  });
  const asset = result.canceled ? null : result.assets[0];
  if (!asset) return null;
  return prepareImage(asset, { maxSide: LONG_EDGE_PX });
}

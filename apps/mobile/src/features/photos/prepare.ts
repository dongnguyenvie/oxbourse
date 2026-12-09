import * as ImagePicker from 'expo-image-picker';
import { prepareImage, type LocalImage } from '@/shared/utils/image';

/** Long edge after resizing; PHO-4 allows up to 1600 px, the app sends 1080 px. */
const LONG_EDGE_PX = 1080;

export type PhotoSource = 'library' | 'camera';

/** `permission` when the camera was denied (the caller offers the OS settings); empty when cancelled. */
export type PickResult = { images: LocalImage[] } | { permission: 'denied' };

/** Opens the library (multi-select up to `limit`) or the camera. */
export async function pickPhotos(source: PhotoSource, limit: number): Promise<PickResult> {
  const options: ImagePicker.ImagePickerOptions = { mediaTypes: ['images'], quality: 1, exif: false };
  let result: ImagePicker.ImagePickerResult;
  if (source === 'camera') {
    const permission = await ImagePicker.requestCameraPermissionsAsync();
    if (!permission.granted) return { permission: 'denied' };
    result = await ImagePicker.launchCameraAsync(options);
  } else {
    result = await ImagePicker.launchImageLibraryAsync({
      ...options,
      allowsMultipleSelection: limit > 1,
      selectionLimit: limit,
    });
  }
  if (result.canceled) return { images: [] };
  return {
    images: result.assets.slice(0, limit).map((a) => ({ uri: a.uri, width: a.width, height: a.height })),
  };
}

/**
 * Resizes to 1080 px on the long edge (never up) and re-encodes as JPEG 0.8. Re-encoding
 * drops EXIF, GPS included (PHO-4).
 */
export function preparePhoto(image: LocalImage): Promise<LocalImage> {
  return prepareImage(image, { maxSide: LONG_EDGE_PX });
}

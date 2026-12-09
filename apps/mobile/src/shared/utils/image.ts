import { ImageManipulator, SaveFormat } from 'expo-image-manipulator';

/** A picked or prepared image: a local file uri and its pixel size. */
export type LocalImage = { uri: string; width: number; height: number };

/** Every upload the app prepares is a JPEG (`prepareImage`). */
export const IMAGE_CONTENT_TYPE = 'image/jpeg';

/**
 * The one image pipeline before an upload (ENG-342): resizes to `maxSide` px on the long edge
 * (never up) and re-encodes as JPEG at `quality`, which drops EXIF, GPS included.
 */
export async function prepareImage(
  image: LocalImage,
  { maxSide, quality = 0.8 }: { maxSide: number; quality?: number },
): Promise<LocalImage> {
  const context = ImageManipulator.manipulate(image.uri);
  if (Math.max(image.width, image.height) > maxSide) {
    context.resize(image.width >= image.height ? { width: maxSide } : { height: maxSide });
  }
  const rendered = await context.renderAsync();
  const saved = await rendered.saveAsync({ compress: quality, format: SaveFormat.JPEG });
  return { uri: saved.uri, width: saved.width, height: saved.height };
}

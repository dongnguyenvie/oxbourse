import { ScrollView } from 'react-native';
import { useTranslation } from 'react-i18next';
import { PHOTO_LIMITS } from '@repo/core';
import { Text } from '@/shared/ui/text';
import { PhotoGrid } from '../components/photo-grid';
import { usePhotoGrid } from '../hooks/use-photo-grid';

/** Gallery tab: the member's own photos, up to `PHOTO_LIMITS.max` (PHO-1): add, remove, make main. */
export function GalleryScreen() {
  const { t } = useTranslation();
  const grid = usePhotoGrid();
  return (
    <ScrollView
      contentInsetAdjustmentBehavior="automatic"
      className="bg-background"
      contentContainerClassName="gap-4 p-5 pb-12"
    >
      <Text className="text-sm text-muted-foreground">
        {t('photos.gallery.intro', { max: PHOTO_LIMITS.max })}
      </Text>
      <PhotoGrid grid={grid} />
    </ScrollView>
  );
}

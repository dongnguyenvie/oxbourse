import { Linking } from 'react-native';
import { useTranslation } from 'react-i18next';
import { useDialog } from '@/shared/components/confirm-dialog';
import { useToast } from '@/shared/components/toast';
import { reportError } from '@/core/observability';
import { pickPhotos, type PhotoSource } from '../prepare';
import type { PhotoGridState } from './use-photo-grid';

/** Library / camera choice for an empty slot; picked images are queued on the grid. */
export function usePhotoPicker(grid: PhotoGridState) {
  const { t } = useTranslation();
  const dialog = useDialog();
  const toast = useToast();

  async function pick(source: PhotoSource) {
    try {
      const result = await pickPhotos(source, grid.freeSlots);
      if ('permission' in result) {
        const settings = await dialog.confirm({
          title: t('photos.cameraDeniedTitle'),
          body: t('photos.cameraDeniedBody'),
          confirmLabel: t('common.openSettings'),
        });
        if (settings) void Linking.openSettings();
        return;
      }
      grid.add(result.images);
    } catch (e) {
      reportError(e, 'photos.picker');
      toast.show(t('errors.unknown'));
    }
  }

  return async () => {
    const source = await dialog.choose<PhotoSource>({
      title: t('photos.addTitle'),
      actions: [
        { value: 'library', label: t('photos.library') },
        { value: 'camera', label: t('photos.camera') },
      ],
    });
    if (source) void pick(source);
  };
}

import { Image } from 'expo-image';
import { useState } from 'react';
import { Plus, RotateCw, X } from 'lucide-react-native';
import { ActivityIndicator, Pressable, View } from 'react-native';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import { PHOTO_LIMITS } from '@repo/core';
import { Text } from '@/shared/ui/text';
import { errorMessage, type ApiError, type Photo } from '@/core/api';
import { cn } from '@/shared/utils/cn';
import type { PhotoGridState, PhotoUpload } from '../hooks/use-photo-grid';
import { usePhotoPicker } from '../hooks/use-photo-picker';
import { useThemeColors } from '@/shared/theme/use-theme-colors';
import { COLORS } from '@/shared/theme/colors';

const TILE = 'overflow-hidden rounded-md';
/** Size of a tile in the wrapping grid. */
const GRID_TILE = 'aspect-[2/3] w-[31.5%]';

/** Message for an upload, delete or reorder failure (`photos.errors.<CODE>`, then the shared `errors.*`). */
function photoErrorMessage(t: TFunction, error: ApiError) {
  return errorMessage(t, 'photos', error);
}

function RemoveButton({ onPress, label }: { onPress: () => void; label: string }) {
  const colors = useThemeColors();
  return (
    <Pressable
      className="absolute right-1 top-1 size-7 items-center justify-center rounded-full bg-card shadow shadow-black/30"
      onPress={onPress}
      aria-label={label}
      hitSlop={8}
    >
      <X size={16} color={colors.ink} />
    </Pressable>
  );
}

function PhotoTile({
  photo,
  main,
  removing,
  onRemove,
  onMakeMain,
}: {
  photo: Photo;
  main: boolean;
  removing: boolean;
  onRemove: () => void;
  onMakeMain: () => void;
}) {
  const colors = useThemeColors();
  const { t } = useTranslation();
  return (
    <View className={cn(TILE, GRID_TILE)}>
      <Image source={{ uri: photo.url }} style={{ flex: 1 }} contentFit="cover" />
      {main ? (
        <View className="absolute left-1 top-1 rounded-full bg-primary px-2 py-0.5">
          <Text className="text-xs font-semibold text-white">{t('photos.main')}</Text>
        </View>
      ) : (
        <Pressable
          className="absolute bottom-1 left-1 rounded-full bg-black/60 px-2 py-0.5"
          onPress={onMakeMain}
          disabled={removing}
          aria-label={t('photos.makeMain')}
        >
          <Text className="text-xs text-white">{t('photos.makeMain')}</Text>
        </Pressable>
      )}
      {removing ? (
        <View className="absolute inset-0 items-center justify-center bg-white/60">
          <ActivityIndicator color={colors.primary} />
        </View>
      ) : (
        <RemoveButton onPress={onRemove} label={t('photos.remove')} />
      )}
    </View>
  );
}

function UploadTile({
  upload,
  onRetry,
  onDiscard,
}: {
  upload: PhotoUpload;
  onRetry: () => void;
  onDiscard: () => void;
}) {
  const { t } = useTranslation();
  const failed = upload.status === 'failed';
  return (
    <View className={cn(TILE, GRID_TILE)}>
      <Image source={{ uri: upload.original.uri }} style={{ flex: 1, opacity: 0.6 }} contentFit="cover" />
      {failed ? (
        <Pressable
          className="absolute inset-0 items-center justify-center gap-1 bg-black/50 p-2"
          onPress={onRetry}
          aria-label={t('common.retry')}
        >
          <RotateCw size={22} color={COLORS.white} />
          <Text className="text-center text-xs font-semibold text-white">{t('common.retry')}</Text>
          <Text className="text-center text-[10px] text-white/80" numberOfLines={3}>
            {upload.error ? photoErrorMessage(t, upload.error) : t('errors.unknown')}
          </Text>
        </Pressable>
      ) : (
        <View className="absolute inset-x-2 bottom-2 h-1.5 overflow-hidden rounded-full bg-white/60">
          <View className="h-full bg-primary" style={{ width: `${Math.round(upload.progress * 100)}%` }} />
        </View>
      )}
      {failed ? <RemoveButton onPress={onDiscard} label={t('photos.remove')} /> : null}
    </View>
  );
}

function EmptyTile({ onPress }: { onPress?: () => void }) {
  const { t } = useTranslation();
  return (
    <Pressable
      className={cn(
        TILE,
        GRID_TILE,
        'items-center justify-center border-2 border-dashed border-input bg-muted',
      )}
      onPress={onPress}
      disabled={!onPress}
      aria-label={t('photos.add')}
    >
      <View className="size-8 items-center justify-center rounded-full bg-primary">
        <Plus size={20} color={COLORS.white} />
      </View>
    </Pressable>
  );
}

/** 3×3 grid: server photos in position order, uploads in flight, then empty slots that open the picker. */
export function PhotoGrid({ grid }: { grid: PhotoGridState }) {
  const { t } = useTranslation();
  const choose = usePhotoPicker(grid);
  const [error, setError] = useState<ApiError | null>(null);
  const emptyCount = Math.max(0, PHOTO_LIMITS.max - grid.photos.length - grid.uploads.length);

  return (
    <View className="gap-3">
      <View className="flex-row flex-wrap justify-between gap-y-3">
        {grid.photos.map((photo, index) => (
          <PhotoTile
            key={photo.id}
            photo={photo}
            main={index === 0}
            removing={grid.removing === photo.id}
            onRemove={() =>
              void grid.remove(photo.id).then((result) => setError(result.ok ? null : result.error))
            }
            onMakeMain={() =>
              void grid
                .reorder([photo.id, ...grid.photos.filter((p) => p.id !== photo.id).map((p) => p.id)])
                .then((result) => setError(result.ok ? null : result.error))
            }
          />
        ))}
        {grid.uploads.map((upload) => (
          <UploadTile
            key={upload.key}
            upload={upload}
            onRetry={() => grid.retry(upload)}
            onDiscard={() => grid.discard(upload.key)}
          />
        ))}
        {Array.from({ length: emptyCount }, (_, i) => (
          <EmptyTile key={`empty-${i}`} onPress={grid.loading ? undefined : choose} />
        ))}
      </View>
      {error ? <Text className="text-danger">{photoErrorMessage(t, error)}</Text> : null}
    </View>
  );
}

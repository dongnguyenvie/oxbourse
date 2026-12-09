import { memberPhotos } from '~/core/api/__generated__/member/photos/photos';
import type { Photo } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref, type MaybeRefOrGetter, toValue } from 'vue';

/** Another member's gallery in order; `NOT_FOUND` when hidden or blocked. */
export function useMemberPhotos(memberId: MaybeRefOrGetter<string>) {
  const photos = ref<Photo[]>([]);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    loading.value = true;
    failure.value = null;
    try {
      const data = await memberPhotos(toValue(memberId));
      photos.value = [...(data.data ?? [])].sort((a, b) => a.position - b.position);
    } catch (error) {
      failure.value = errorFailure(error);
    } finally {
      loading.value = false;
    }
  }

  return { photos, loading, failure, refresh };
}

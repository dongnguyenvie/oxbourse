import { redirectLink } from '@/features/notifications';

/** `boilerplate://chats|home` links opened from outside the app (NTF-16, NTF-17). */
export async function redirectSystemPath({ path }: { path: string; initial: boolean }) {
  return redirectLink(path);
}

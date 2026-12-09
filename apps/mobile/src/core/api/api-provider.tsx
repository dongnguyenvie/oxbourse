import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { sessionStore, useSessionState } from '@/core/session';

/** One cache per sign-in: errors surface to the hook instead of retrying behind the screen. */
function createQueryClient() {
  return new QueryClient({ defaultOptions: { queries: { retry: false, refetchOnWindowFocus: false } } });
}

/** React Query provider; swaps in a new client (empty cache) when the member signs in or out. */
export function ApiProvider({ children }: { children: ReactNode }) {
  const { status } = useSessionState();
  const [client, setClient] = useState(createQueryClient);
  const settled = useRef<typeof status | null>(null);

  useEffect(() => {
    sessionStore.bootstrap();
  }, []);

  useEffect(() => {
    if (status === 'loading') return;
    if (settled.current && settled.current !== status) setClient(createQueryClient());
    settled.current = status;
  }, [status]);

  return <QueryClientProvider client={client}>{children}</QueryClientProvider>;
}

import { createContext, useCallback, useContext, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from '@/shared/ui/alert-dialog';
import { Button } from '@/shared/ui/button';
import { Text } from '@/shared/ui/text';

type DialogAction<T extends string> = { value: T; label: string; destructive?: boolean };

export type ChooseOptions<T extends string> = {
  title: string;
  body?: string;
  actions: DialogAction<T>[];
  /** Defaults to `common.cancel`. */
  cancelLabel?: string;
};

export type ConfirmOptions = {
  title: string;
  body?: string;
  confirmLabel: string;
  cancelLabel?: string;
  destructive?: boolean;
};

type DialogApi = {
  /** Resolves with the picked action's value, or null on cancel / dismiss. */
  choose: <T extends string>(options: ChooseOptions<T>) => Promise<T | null>;
  /** Resolves true when the member confirms. */
  confirm: (options: ConfirmOptions) => Promise<boolean>;
};

type Pending = { options: ChooseOptions<string>; resolve: (value: string | null) => void };

const DialogContext = createContext<DialogApi | null>(null);

/**
 * The app's one confirmation mechanism (ENG-105): an Ember & Plum AlertDialog driven imperatively,
 * so hooks and handlers can `await dialog.confirm(...)` the way they would call `Alert.alert`.
 */
export function DialogProvider({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const [pending, setPending] = useState<Pending | null>(null);
  // The primitive closes before it calls the action's onPress, so settle the dismiss a tick later.
  const picked = useRef(false);

  const choose = useCallback(
    <T extends string>(options: ChooseOptions<T>) =>
      new Promise<T | null>((resolve) => {
        picked.current = false;
        setPending({ options, resolve: resolve as (value: string | null) => void });
      }),
    [],
  );
  const confirm = useCallback(
    async ({ confirmLabel, destructive, ...rest }: ConfirmOptions) =>
      (await choose({ ...rest, actions: [{ value: 'confirm', label: confirmLabel, destructive }] })) ===
      'confirm',
    [choose],
  );
  const api = useRef<DialogApi>({ choose, confirm }).current;

  const settle = (value: string | null) => {
    pending?.resolve(value);
    setPending(null);
  };
  const onOpenChange = (open: boolean) => {
    if (open) return;
    queueMicrotask(() => {
      if (!picked.current) settle(null);
    });
  };

  return (
    <DialogContext.Provider value={api}>
      {children}
      <AlertDialog open={pending !== null} onOpenChange={onOpenChange}>
        {pending ? (
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>{pending.options.title}</AlertDialogTitle>
              {pending.options.body ? (
                <AlertDialogDescription>{pending.options.body}</AlertDialogDescription>
              ) : null}
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>
                <Text>{pending.options.cancelLabel ?? t('common.cancel')}</Text>
              </AlertDialogCancel>
              {/* The footer stacks bottom-up; reverse so the first action sits on top. */}
              {[...pending.options.actions].reverse().map((action) => (
                <AlertDialogAction
                  key={action.value}
                  className={action.destructive ? 'bg-danger' : undefined}
                  onPress={() => {
                    picked.current = true;
                    settle(action.value);
                  }}
                >
                  <Text>{action.label}</Text>
                </AlertDialogAction>
              ))}
            </AlertDialogFooter>
          </AlertDialogContent>
        ) : null}
      </AlertDialog>
    </DialogContext.Provider>
  );
}

export function useDialog(): DialogApi {
  const api = useContext(DialogContext);
  if (!api) throw new Error('useDialog needs <DialogProvider> (root layout)');
  return api;
}

/**
 * A notice only its own buttons close (moderation warning, MOD-36): declarative, because it
 * follows server state rather than a tap. `children` sits under the body (e.g. a failure line);
 * `actions` stack top-down, the first one primary.
 */
export function NoticeDialog({
  open,
  title,
  body,
  children,
  actions,
}: {
  open: boolean;
  title: string;
  body?: string;
  children?: ReactNode;
  actions: { label: string; onPress: () => void; disabled?: boolean; variant?: 'default' | 'link' }[];
}) {
  return (
    <AlertDialog open={open} onOpenChange={() => undefined}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          {body ? <AlertDialogDescription>{body}</AlertDialogDescription> : null}
          {children}
        </AlertDialogHeader>
        <AlertDialogFooter>
          {[...actions].reverse().map((action) => (
            <Button
              key={action.label}
              variant={action.variant}
              disabled={action.disabled}
              onPress={action.onPress}
            >
              <Text>{action.label}</Text>
            </Button>
          ))}
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

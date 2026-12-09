import { useI18n } from '#imports';

/** The action's label (`admin.audit.actions.<key with _ for .>`); a key the console does not know shows as is. */
export function useAuditActionLabel() {
  const { t, te } = useI18n();
  return (action: string) => {
    const key = `admin.audit.actions.${action.replaceAll('.', '_')}`;
    return te(key) ? t(key) : action;
  };
}

import { isSupportCategory } from '../categories';
import { SupportForm } from '../components/support-form';

/** Contact support / Send feedback (APP-15, APP-16); `?category=FEEDBACK` preselects. */
export function SupportScreen({ category }: { category?: string }) {
  return <SupportForm initialCategory={isSupportCategory(category) ? category : undefined} />;
}

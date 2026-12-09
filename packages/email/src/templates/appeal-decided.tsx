import { CtaButton } from '../components/cta-button';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import type { EmailLocale } from './otp-code';

/**
 * Member mail: a moderator decided the member's appeal against a ban or a
 * suspension (MOD-88). Generic text only; the moderator's note never goes out.
 */
export interface AppealDecidedProps {
  outcome: 'upheld' | 'overturned';
  sanction: 'ban' | 'suspension';
  /** Overturned: the sign-in page. Upheld: the Community Guidelines. */
  linkUrl: string;
  locale?: EmailLocale;
}

interface AppealCopy {
  subject: string;
  preview: string;
  heading: string;
  body: string;
  cta: string;
}

type OutcomeCopy = Record<
  AppealDecidedProps['outcome'],
  (sanction: AppealDecidedProps['sanction']) => AppealCopy
>;

interface LocaleCopy {
  outcomes: OutcomeCopy;
  footerReason: string;
}

export const appealDecidedCopy: Record<EmailLocale, LocaleCopy> = {
  en: {
    outcomes: {
      overturned: (sanction) => ({
        subject: 'Your Boilerplate appeal was accepted',
        preview: 'Your account is restored.',
        heading: 'Your appeal was accepted',
        body: `We reviewed your appeal and lifted the ${sanction === 'ban' ? 'ban' : 'suspension'} on your account. You can sign in to Boilerplate again.`,
        cta: 'Sign in',
      }),
      upheld: (sanction) => ({
        subject: 'Your Boilerplate appeal was reviewed',
        preview: 'The decision on your account stands.',
        heading: 'Your appeal was reviewed',
        body: `A moderator reviewed your appeal carefully. The ${sanction === 'ban' ? 'ban' : 'suspension'} on your account stays in place because it breaks our Community Guidelines. This decision is final.`,
        cta: 'Read the Community Guidelines',
      }),
    },
    footerReason: 'You are receiving this because you appealed a decision on your Boilerplate account.',
  },
  vi: {
    outcomes: {
      overturned: (sanction) => ({
        subject: 'Kháng nghị Boilerplate của bạn đã được chấp nhận',
        preview: 'Tài khoản của bạn đã được khôi phục.',
        heading: 'Kháng nghị của bạn đã được chấp nhận',
        body: `Chúng tôi đã xem xét kháng nghị và gỡ ${sanction === 'ban' ? 'lệnh cấm' : 'lệnh tạm khóa'} cho tài khoản của bạn. Bạn có thể đăng nhập lại Boilerplate. Các lượt ghép đôi đã kết thúc do lệnh cấm sẽ không được mở lại.`,
        cta: 'Đăng nhập',
      }),
      upheld: (sanction) => ({
        subject: 'Kháng nghị Boilerplate của bạn đã được xem xét',
        preview: 'Quyết định đối với tài khoản của bạn được giữ nguyên.',
        heading: 'Kháng nghị của bạn đã được xem xét',
        body: `Người kiểm duyệt đã xem xét kỹ kháng nghị của bạn. ${sanction === 'ban' ? 'Lệnh cấm' : 'Lệnh tạm khóa'} đối với tài khoản của bạn được giữ nguyên vì vi phạm Nguyên tắc cộng đồng. Đây là quyết định cuối cùng.`,
        cta: 'Đọc Nguyên tắc cộng đồng',
      }),
    },
    footerReason:
      'Bạn nhận được email này vì bạn đã kháng nghị một quyết định đối với tài khoản Boilerplate của mình.',
  },
};

export function appealDecidedSubject({ outcome, sanction, locale = 'en' }: AppealDecidedProps): string {
  return appealDecidedCopy[locale].outcomes[outcome](sanction).subject;
}

export const appealDecidedPreviewProps = {
  outcome: 'overturned',
  sanction: 'ban',
  linkUrl: 'http://localhost:3000/sign-in',
  locale: 'en',
} satisfies AppealDecidedProps;

export function AppealDecided({ outcome, sanction, linkUrl, locale = 'en' }: AppealDecidedProps) {
  const { footerReason, outcomes } = appealDecidedCopy[locale];
  const copy = outcomes[outcome](sanction);
  return (
    <Layout preview={copy.preview} lang={locale} footerReason={footerReason}>
      <Heading>{copy.heading}</Heading>
      <Paragraph>{copy.body}</Paragraph>
      <CtaButton href={linkUrl}>{copy.cta}</CtaButton>
    </Layout>
  );
}

function AppealDecidedPreview(props: Partial<AppealDecidedProps>) {
  return <AppealDecided {...appealDecidedPreviewProps} {...props} />;
}

AppealDecidedPreview.PreviewProps = appealDecidedPreviewProps;

export default AppealDecidedPreview;

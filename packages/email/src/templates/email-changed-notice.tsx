import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import type { EmailLocale } from './otp-code';

/** Member mail to the previous address after a change of account email (ACC-47). No link, no code. */
export interface EmailChangedNoticeProps {
  locale?: EmailLocale;
}

interface NoticeCopy {
  subject: string;
  heading: string;
  body: string;
  footerReason: string;
}

export const emailChangedNoticeCopy: Record<EmailLocale, NoticeCopy> = {
  en: {
    subject: 'Your Boilerplate email was changed',
    heading: 'Your email was changed',
    body: "Your Boilerplate email was changed. If this wasn't you, contact support.",
    footerReason: 'You are receiving this because this address was the email on a Boilerplate account.',
  },
  vi: {
    subject: 'Email Boilerplate của bạn đã được thay đổi',
    heading: 'Email của bạn đã được thay đổi',
    body: 'Email Boilerplate của bạn đã được thay đổi. Nếu không phải bạn, hãy liên hệ bộ phận hỗ trợ.',
    footerReason: 'Bạn nhận được email này vì địa chỉ này từng là email của một tài khoản Boilerplate.',
  },
};

export const emailChangedNoticePreviewProps = { locale: 'en' } satisfies EmailChangedNoticeProps;

export function EmailChangedNotice({ locale = 'en' }: EmailChangedNoticeProps) {
  const copy = emailChangedNoticeCopy[locale];
  return (
    <Layout preview={copy.heading} lang={locale} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>
      <Paragraph>{copy.body}</Paragraph>
    </Layout>
  );
}

function EmailChangedNoticePreview(props: Partial<EmailChangedNoticeProps>) {
  return <EmailChangedNotice {...emailChangedNoticePreviewProps} {...props} />;
}

EmailChangedNoticePreview.PreviewProps = emailChangedNoticePreviewProps;

export default EmailChangedNoticePreview;

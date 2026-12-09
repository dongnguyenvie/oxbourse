import { Section } from '@react-email/components';
import { Callout } from '../components/callout';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { QuotedText } from '../components/quoted-text';
import { theme } from '../theme';
import type { EmailLocale } from './otp-code';

/**
 * Demo only (ACC-155, `SMS_PROVIDER=email`): an SMS delivered as an email to
 * `<E.164 digits>@<SMS_EMAIL_DOMAIN>`, so a shared catch-all inbox (Mailpit) shows it. The
 * SMS text is shown verbatim; it carries the code for a sign-in SMS.
 */
export interface SmsSandboxProps {
  /** The number the SMS was for, E.164 (`+84912345678`). */
  toE164: string;
  /** The SMS text exactly as it would be sent. */
  body: string;
  locale?: EmailLocale;
}

interface SmsSandboxCopy {
  subject: (toE164: string, body: string) => string;
  heading: string;
  intro: (toE164: string) => string;
  demoNote: string;
  footerReason: string;
}

export const smsSandboxCopy: Record<EmailLocale, SmsSandboxCopy> = {
  en: {
    subject: (toE164, body) => `[Demo SMS] ${toE164}: ${body}`,
    heading: 'Demo SMS',
    intro: (toE164) => `This is the text message Boilerplate sent to ${toE164}:`,
    demoNote:
      'This environment is a demo: text messages are delivered to this inbox instead of the phone. The live Boilerplate app sends a real SMS.',
    footerReason: 'You are receiving this because this demo environment delivers text messages by email.',
  },
  vi: {
    subject: (toE164, body) => `[SMS demo] ${toE164}: ${body}`,
    heading: 'SMS demo',
    intro: (toE164) => `Đây là tin nhắn Boilerplate đã gửi tới ${toE164}:`,
    demoNote:
      'Đây là môi trường demo: tin nhắn được gửi vào hộp thư này thay vì tới điện thoại. Ứng dụng Boilerplate chính thức gửi SMS thật.',
    footerReason: 'Bạn nhận được email này vì môi trường demo gửi tin nhắn SMS qua email.',
  },
};

export const smsSandboxPreviewProps = {
  toE164: '+84912345678',
  body: '482913 is your Boilerplate code. It expires in 10 minutes.',
  locale: 'en',
} satisfies SmsSandboxProps;

export function SmsSandbox({ toE164, body, locale = 'en' }: SmsSandboxProps) {
  const copy = smsSandboxCopy[locale];
  return (
    <Layout preview={body} lang={locale} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>

      <Paragraph>{copy.intro(toE164)}</Paragraph>

      <Section
        style={{
          margin: '16px 0 0',
          padding: '16px',
          backgroundColor: theme.color.paperAlt,
          border: `1px solid ${theme.color.line}`,
          borderRadius: theme.size.radius,
        }}
      >
        <QuotedText text={body} />
      </Section>

      <Callout tone="warn">{copy.demoNote}</Callout>
    </Layout>
  );
}

function SmsSandboxPreview(props: Partial<SmsSandboxProps>) {
  return <SmsSandbox {...smsSandboxPreviewProps} {...props} />;
}

SmsSandboxPreview.PreviewProps = smsSandboxPreviewProps;

export default SmsSandboxPreview;

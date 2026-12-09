import { Section, Text } from '@react-email/components';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { theme } from '../theme';

export type EmailLocale = 'en' | 'vi';

/**
 * Member mail: the one-time code for email sign-in. The code is the whole
 * message, so it is set large and selectable; there is no link to click, which
 * keeps the flow phishing-resistant and works when the app is on another device.
 */
export interface OtpCodeProps {
  /** Digits only, e.g. `482913`. */
  code: string;
  /** How long the code stays valid, in minutes. */
  expiresInMinutes: number;
  locale?: EmailLocale;
}

interface OtpCopy {
  subject: (code: string) => string;
  preview: (code: string) => string;
  heading: string;
  body: (minutes: number) => string;
  ignore: string;
  footerReason: string;
}

export const otpCodeCopy: Record<EmailLocale, OtpCopy> = {
  en: {
    subject: (code) => `${code} is your Boilerplate code`,
    preview: (code) => `Your sign-in code is ${code}`,
    heading: 'Your sign-in code',
    body: (minutes) =>
      `Enter this code in Boilerplate to sign in. It expires in ${minutes} ${minutes === 1 ? 'minute' : 'minutes'}.`,
    ignore: "If you didn't try to sign in, you can ignore this email. Nobody can sign in without this code.",
    footerReason: 'You are receiving this because someone entered this address to sign in to Boilerplate.',
  },
  vi: {
    subject: (code) => `${code} là mã Boilerplate của bạn`,
    preview: (code) => `Mã đăng nhập của bạn là ${code}`,
    heading: 'Mã đăng nhập của bạn',
    body: (minutes) => `Nhập mã này trong Boilerplate để đăng nhập. Mã hết hạn sau ${minutes} phút.`,
    ignore:
      'Nếu bạn không yêu cầu đăng nhập, hãy bỏ qua email này. Không ai có thể đăng nhập nếu không có mã này.',
    footerReason: 'Bạn nhận được email này vì có người đã nhập địa chỉ này để đăng nhập Boilerplate.',
  },
};

export const otpCodePreviewProps = {
  code: '482913',
  expiresInMinutes: 10,
  locale: 'en',
} satisfies OtpCodeProps;

export function OtpCode({ code, expiresInMinutes, locale = 'en' }: OtpCodeProps) {
  const copy = otpCodeCopy[locale];
  return (
    <Layout preview={copy.preview(code)} lang={locale} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>

      <Paragraph>{copy.body(expiresInMinutes)}</Paragraph>

      <Section
        style={{
          margin: '20px 0 0',
          padding: '16px',
          backgroundColor: theme.color.paperAlt,
          border: `1px solid ${theme.color.line}`,
          borderRadius: theme.size.radius,
          textAlign: 'center',
        }}
      >
        <Text
          style={{
            margin: 0,
            fontSize: 32,
            lineHeight: '40px',
            letterSpacing: '0.3em',
            fontWeight: 700,
            fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
            color: theme.color.ink,
          }}
        >
          {code}
        </Text>
      </Section>

      <Section style={{ margin: '20px 0 0' }}>
        <Text style={{ margin: 0, fontSize: 14, lineHeight: '21px', color: theme.color.inkSoft }}>
          {copy.ignore}
        </Text>
      </Section>
    </Layout>
  );
}

function OtpCodePreview(props: Partial<OtpCodeProps>) {
  return <OtpCode {...otpCodePreviewProps} {...props} />;
}

OtpCodePreview.PreviewProps = otpCodePreviewProps;

export default OtpCodePreview;

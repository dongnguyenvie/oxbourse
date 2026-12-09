import { Section, Text } from '@react-email/components';
import { CtaButton } from '../components/cta-button';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { theme } from '../theme';
import type { EmailLocale } from './otp-code';

/**
 * Member mail: the personal data export is ready (ACC-142). The link opens the app's data page, which
 * needs a signed-in session; the file itself is never attached.
 */
export interface DataExportReadyProps {
  /** Web page where the signed-in member downloads the file. */
  downloadUrl: string;
  /** When the download stops working (ISO timestamp). */
  expiresAt: string;
  locale?: EmailLocale;
}

interface ReadyCopy {
  subject: string;
  preview: string;
  heading: string;
  body: string;
  expires: (when: string) => string;
  cta: string;
  signIn: string;
  ignore: string;
  footerReason: string;
}

export const dataExportReadyCopy: Record<EmailLocale, ReadyCopy> = {
  en: {
    subject: 'Your Boilerplate data is ready to download',
    preview: 'Your copy of your Boilerplate data is ready',
    heading: 'Your data is ready',
    body: 'The copy of your Boilerplate data that you asked for is ready. It is a ZIP file with your account, photos, messages you sent, safety actions, consents and subscriptions.',
    expires: (when) => `The download is available until ${when}.`,
    cta: 'Download my data',
    signIn: 'You need to be signed in to Boilerplate to download it.',
    ignore: "If you didn't ask for this, you can ignore this email and change how you sign in from Settings.",
    footerReason:
      'You are receiving this because a data download was requested for your Boilerplate account.',
  },
  vi: {
    subject: 'Dữ liệu Boilerplate của bạn đã sẵn sàng để tải về',
    preview: 'Bản sao dữ liệu Boilerplate của bạn đã sẵn sàng',
    heading: 'Dữ liệu của bạn đã sẵn sàng',
    body: 'Bản sao dữ liệu Boilerplate mà bạn yêu cầu đã sẵn sàng. Đó là một tệp ZIP gồm tài khoản, ảnh, tin nhắn bạn đã gửi, thao tác an toàn, các đồng ý và gói đăng ký của bạn.',
    expires: (when) => `Bạn có thể tải về đến hết ngày ${when}.`,
    cta: 'Tải dữ liệu của tôi',
    signIn: 'Bạn cần đăng nhập vào Boilerplate để tải về.',
    ignore:
      'Nếu bạn không yêu cầu việc này, hãy bỏ qua email và kiểm tra cách đăng nhập của bạn trong Cài đặt.',
    footerReason: 'Bạn nhận được email này vì có yêu cầu tải dữ liệu cho tài khoản Boilerplate của bạn.',
  },
};

export const dataExportReadyPreviewProps = {
  downloadUrl: 'http://localhost:3000/app/settings/data',
  expiresAt: '2026-10-27T10:00:00.000Z',
  locale: 'en',
} satisfies DataExportReadyProps;

function formatExpiry(expiresAt: string, locale: EmailLocale): string {
  return new Intl.DateTimeFormat(locale === 'vi' ? 'vi-VN' : 'en-US', {
    timeZone: 'UTC',
    day: 'numeric',
    month: 'long',
    year: 'numeric',
  }).format(new Date(expiresAt));
}

export function DataExportReady({ downloadUrl, expiresAt, locale = 'en' }: DataExportReadyProps) {
  const copy = dataExportReadyCopy[locale];
  return (
    <Layout preview={copy.preview} lang={locale} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>
      <Paragraph>{copy.body}</Paragraph>
      <Paragraph>{copy.expires(`${formatExpiry(expiresAt, locale)} (UTC)`)}</Paragraph>
      <CtaButton href={downloadUrl}>{copy.cta}</CtaButton>
      <Section style={{ margin: '20px 0 0' }}>
        <Text style={{ margin: '0 0 8px', fontSize: 14, lineHeight: '21px', color: theme.color.inkSoft }}>
          {copy.signIn}
        </Text>
        <Text style={{ margin: 0, fontSize: 14, lineHeight: '21px', color: theme.color.inkSoft }}>
          {copy.ignore}
        </Text>
      </Section>
    </Layout>
  );
}

function DataExportReadyPreview(props: Partial<DataExportReadyProps>) {
  return <DataExportReady {...dataExportReadyPreviewProps} {...props} />;
}

DataExportReadyPreview.PreviewProps = dataExportReadyPreviewProps;

export default DataExportReadyPreview;

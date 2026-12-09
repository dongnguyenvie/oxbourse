import { Section, Text } from '@react-email/components';
import { CtaButton } from '../components/cta-button';
import { Heading, Paragraph } from '../components/heading';
import { Layout } from '../components/layout';
import { theme } from '../theme';
import type { EmailLocale } from './otp-code';

/**
 * Staff mail: a reconciliation run recorded drift (LED-50, LED-53). Sent to the staff whose role
 * grants `exchange:ledger_read`; the drift itself is read in the admin console, not mailed.
 */
export interface LedgerDriftAlertProps {
  /** The reconciliation run that recorded drift. */
  runId: string;
  /** The admin console, where the run's drift is read. */
  adminUrl: string;
  locale?: EmailLocale;
}

interface DriftCopy {
  subject: string;
  preview: string;
  heading: string;
  body: string;
  runLabel: string;
  cta: string;
  footerReason: string;
}

export const ledgerDriftAlertCopy: Record<EmailLocale, DriftCopy> = {
  en: {
    subject: 'Ledger reconciliation found drift',
    preview: 'A ledger reconciliation run recorded drift',
    heading: 'Ledger drift detected',
    body: 'A reconciliation run found a difference between the ledger and what it should equal. Nothing was corrected automatically: review the run in the admin console.',
    runLabel: 'Reconciliation run',
    cta: 'Open the admin console',
    footerReason: 'You are receiving this because your admin role can read the ledger.',
  },
  vi: {
    subject: 'Đối soát sổ cái phát hiện chênh lệch',
    preview: 'Một lần đối soát sổ cái ghi nhận chênh lệch',
    heading: 'Phát hiện chênh lệch sổ cái',
    body: 'Một lần đối soát phát hiện sổ cái lệch so với giá trị đúng. Hệ thống không tự sửa: hãy xem lần chạy trong trang quản trị.',
    runLabel: 'Lần đối soát',
    cta: 'Mở trang quản trị',
    footerReason: 'Bạn nhận được email này vì vai trò quản trị của bạn được đọc sổ cái.',
  },
};

export const ledgerDriftAlertPreviewProps = {
  runId: '0192f3a0-7b1c-7c3e-9a53-5d1f2e8b4c10',
  adminUrl: 'http://localhost:3000/admin',
  locale: 'en',
} satisfies LedgerDriftAlertProps;

export function LedgerDriftAlert({ runId, adminUrl, locale = 'en' }: LedgerDriftAlertProps) {
  const copy = ledgerDriftAlertCopy[locale];
  return (
    <Layout preview={copy.preview} lang={locale} footerReason={copy.footerReason}>
      <Heading>{copy.heading}</Heading>
      <Paragraph>{copy.body}</Paragraph>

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
        <Text style={{ margin: '0 0 6px', fontSize: 13, color: theme.color.inkSoft }}>{copy.runLabel}</Text>
        <Text
          style={{
            margin: 0,
            fontSize: 15,
            fontFamily: 'ui-monospace, SFMono-Regular, Menlo, monospace',
            color: theme.color.ink,
            wordBreak: 'break-all',
          }}
        >
          {runId}
        </Text>
      </Section>

      <CtaButton href={adminUrl}>{copy.cta}</CtaButton>
    </Layout>
  );
}

function LedgerDriftAlertPreview(props: Partial<LedgerDriftAlertProps>) {
  return <LedgerDriftAlert {...ledgerDriftAlertPreviewProps} {...props} />;
}

LedgerDriftAlertPreview.PreviewProps = ledgerDriftAlertPreviewProps;

export default LedgerDriftAlertPreview;

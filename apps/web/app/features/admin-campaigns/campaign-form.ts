import { CampaignSegment, CampaignStatus } from '@repo/core';
import type { CampaignContent } from '~/core/api/__generated__/admin/models';
import type { SoftBadge } from '~/shared/ui/badge';
import type { AdminCampaignRow } from './composables/use-admin-campaigns';
export const CAMPAIGN_SEGMENTS = Object.values(CampaignSegment);

/** MKT-11: only a draft is edited; a scheduled one can still be cancelled. */
export const isEditable = (campaign: Pick<AdminCampaignRow, 'status'> | null) =>
  !campaign || campaign.status === CampaignStatus.DRAFT;

export const STATUS_VARIANT: Record<CampaignStatus, SoftBadge> = {
  [CampaignStatus.DRAFT]: { variant: 'soft', tone: 'muted' },
  [CampaignStatus.SCHEDULED]: { variant: 'soft', tone: 'warning' },
  [CampaignStatus.SENDING]: { variant: 'soft', tone: 'plum' },
  [CampaignStatus.SENT]: { variant: 'soft', tone: 'success' },
  [CampaignStatus.CANCELLED]: { variant: 'soft', tone: 'danger' },
};

/** The editor form; empty optional fields go to the API as null. */
export interface CampaignForm {
  name: string;
  segment: CampaignSegment;
  subjectEn: string;
  subjectVi: string;
  previewEn: string;
  previewVi: string;
  bodyEn: string;
  bodyVi: string;
  ctaLabelEn: string;
  ctaLabelVi: string;
  ctaUrl: string;
}

export function emptyCampaignForm(): CampaignForm {
  return {
    name: '',
    segment: CampaignSegment.ALL_OPTED_IN,
    subjectEn: '',
    subjectVi: '',
    previewEn: '',
    previewVi: '',
    bodyEn: '',
    bodyVi: '',
    ctaLabelEn: '',
    ctaLabelVi: '',
    ctaUrl: '',
  };
}

export function campaignToForm(campaign: AdminCampaignRow): CampaignForm {
  return {
    name: campaign.name,
    segment: campaign.segment as CampaignSegment,
    subjectEn: campaign.subjectEn,
    subjectVi: campaign.subjectVi,
    previewEn: campaign.previewEn,
    previewVi: campaign.previewVi,
    bodyEn: campaign.bodyEn,
    bodyVi: campaign.bodyVi,
    ctaLabelEn: campaign.ctaLabelEn ?? '',
    ctaLabelVi: campaign.ctaLabelVi ?? '',
    ctaUrl: campaign.ctaUrl ?? '',
  };
}

export function formToInput(form: CampaignForm): CampaignContent {
  const optional = (value: string) => value.trim() || undefined;
  return {
    name: form.name.trim(),
    segment: form.segment,
    subjectEn: form.subjectEn.trim(),
    subjectVi: form.subjectVi.trim(),
    previewEn: optional(form.previewEn),
    previewVi: optional(form.previewVi),
    bodyEn: form.bodyEn.trim(),
    bodyVi: form.bodyVi.trim(),
    ctaLabelEn: optional(form.ctaLabelEn),
    ctaLabelVi: optional(form.ctaLabelVi),
    ctaUrl: optional(form.ctaUrl),
  };
}

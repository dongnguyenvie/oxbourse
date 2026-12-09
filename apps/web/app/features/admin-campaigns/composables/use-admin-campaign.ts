import type { CampaignSegment, Locale } from '@repo/core';
import {
  adminCampaign,
  adminCampaignAudience,
  adminCampaignPreview,
  adminCancelCampaign,
  adminCreateCampaign,
  adminScheduleCampaign,
  adminTestSendCampaign,
  adminUpdateCampaign,
} from '~/core/api/__generated__/admin/admin-notifications/admin-notifications';
import type { AdminCampaignPreviewOutputBody, CampaignContent } from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import type { AdminCampaignRow } from './use-admin-campaigns';

export type AdminCampaignPreview = AdminCampaignPreviewOutputBody;

/** Maps an `ActionResult` to another data shape, keeping the failure. */
function mapData<T, U>(result: ActionResult<T>, pick: (data: T) => U): ActionResult<U> {
  return result.failure ? result : { data: pick(result.data), failure: null };
}

/**
 * One campaign's operations for the editor (ADM-34, MKT-7..13): get, save the
 * draft, audience size, preview, test send, schedule and cancel. The editor
 * page keeps the form state; each call hands back the updated row or a failure.
 */
export function useAdminCampaign() {
  async function get(id: string): Promise<ActionResult<AdminCampaignRow>> {
    return mapData(await adminCall(() => adminCampaign(id)), (d) => d.campaign);
  }

  /** MKT-8: members the segment reaches now. */
  async function audience(segment: CampaignSegment): Promise<ActionResult<number>> {
    return mapData(await adminCall(() => adminCampaignAudience({ segment })), (d) => d.count);
  }

  /** Creates the draft without `id`, updates it with one. */
  async function save(id: string | null, input: CampaignContent): Promise<ActionResult<AdminCampaignRow>> {
    const result = await adminCall(() => (id ? adminUpdateCampaign(id, input) : adminCreateCampaign(input)));
    return mapData(result, (d) => d.campaign);
  }

  /** MKT-7: the rendered email in one locale. */
  async function preview(id: string, locale: Locale): Promise<ActionResult<AdminCampaignPreview>> {
    return adminCall(() => adminCampaignPreview(id, { locale }));
  }

  /** MKT-13: to the signed-in admin's own address. */
  async function testSend(id: string, locale: Locale): Promise<ApiFailure | null> {
    return (await adminCall(() => adminTestSendCampaign(id, { locale }))).failure;
  }

  /** MKT-11: `scheduledAt` now or up to 30 days ahead. */
  async function schedule(id: string, scheduledAt: string): Promise<ActionResult<AdminCampaignRow>> {
    return mapData(await adminCall(() => adminScheduleCampaign(id, { scheduledAt })), (d) => d.campaign);
  }

  /** A scheduled campaign goes back to draft. */
  async function cancel(id: string): Promise<ActionResult<AdminCampaignRow>> {
    return mapData(await adminCall(() => adminCancelCampaign(id)), (d) => d.campaign);
  }

  return { get, audience, save, preview, testSend, schedule, cancel };
}

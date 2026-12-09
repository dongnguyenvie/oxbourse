import type { ReportContext } from '@repo/core';
import type { BlockedMember } from './blocked';

/** The member a block or report is about, and where it was started from. */
export type SafetyTarget = BlockedMember & { name: string; context: ReportContext };

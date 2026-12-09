import { errorFailure, type ActionResult } from '~/core/api/api-errors';

/**
 * Runs one generated admin service call (`app/core/api/__generated__/admin`, signed with the
 * admin token by `core/api/admin-client.ts`, ADM-1) and resolves to `ActionResult<T>`: the data,
 * or the failure with the API's code (ENG-95, ENG-302). Only `features/admin*` call it (ENG-431).
 */
export async function adminCall<T>(run: () => Promise<T>): Promise<ActionResult<T>> {
  try {
    return { data: await run(), failure: null };
  } catch (error) {
    return { data: null, failure: errorFailure(error) };
  }
}

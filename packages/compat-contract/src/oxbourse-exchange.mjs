// A ccxt exchange class pointed at the Oxbourse compat API (XAP-32). The compat API follows the
// widespread `/api/v3` spot layout (EXC-100), so the class is the ccxt base class of that layout,
// found by its URL shape at runtime (the repository does not name the reference exchange), with
// the Oxbourse base URLs, the `X-OXB-APIKEY` header (XAP-7) and the spot markets only.
import ccxt from 'ccxt';

/** The ccxt class of the `/api/v3` layout: public and private on `/api/v3`, with the margin and
 * futures hosts of that family; of those, the base the regional variants extend. */
export function layoutClass() {
  const hits = [];
  for (const id of ccxt.exchanges) {
    const C = ccxt[id];
    let d;
    try {
      d = new C().describe();
    } catch {
      continue;
    }
    const api = d.urls?.api ?? {};
    if (typeof api.public === 'string' && api.public.endsWith('/api/v3') && api.sapi && api.fapiPublic) {
      hits.push(C);
    }
  }
  // the regional variants subclass the base: keep the one the others extend
  const roots = hits.filter((C) => hits.every((D) => D === C || D.prototype instanceof C));
  if (roots.length !== 1) {
    throw new Error(`expected one ccxt base class of the /api/v3 layout, found ${roots.length}`);
  }
  return roots[0];
}

// the family's API key header (`X-<brand>-APIKEY`) becomes the Oxbourse one
const HEADER_FROM = /^x-(?!oxb-)[a-z]+-apikey$/i;

/** A ccxt client of the compat API at `baseUrl` (`http://host:port`). */
export function oxbourse(baseUrl, { apiKey, secret } = {}) {
  const Base = layoutClass();
  class Oxbourse extends Base {
    describe() {
      const d = super.describe();
      const v3 = `${baseUrl}/api/v3`;
      // every host of the family points here, so no call (and no key) ever leaves the test
      // server: the spot ones to `/api/v3`, the others to a path the compat API does not serve
      const api = {};
      for (const name of Object.keys(d.urls.api)) {
        api[name] = `${baseUrl}/unsupported/${name}`;
      }
      Object.assign(api, { public: v3, private: v3, v3, v1: `${baseUrl}/api/v1` });
      return this.deepExtend(d, {
        id: 'oxbourse',
        name: 'Oxbourse',
        urls: { api },
        options: {
          fetchMarkets: { types: ['spot'] },
          fetchMargins: false,
          fetchCurrencies: false,
          // the compat API serves `trades`, not the aggregated variant (XAP-34)
          fetchTradesMethod: 'publicGetTrades',
          adjustForTimeDifference: false,
          defaultType: 'spot',
        },
      });
    }

    sign(path, api = 'public', method = 'GET', params = {}, headers = undefined, body = undefined) {
      const signed = super.sign(path, api, method, params, headers, body);
      if (signed.headers) {
        const out = {};
        for (const [k, v] of Object.entries(signed.headers)) {
          out[HEADER_FROM.test(k) ? 'X-OXB-APIKEY' : k] = v;
        }
        signed.headers = out;
      }
      return signed;
    }
  }
  return new Oxbourse({ apiKey, secret, enableRateLimit: false, timeout: 15_000 });
}

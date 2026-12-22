/** Knows its path from RELMO_BASE_PATH and has a key for Google Maps. */
export const CONFIGURED = "127.0.0.1:8181";
/** The same without a key. */
export const NO_KEY = "127.0.0.1:8182";
/** The edition for MSL. It knows no path: the proxy in front of it removes the prefix, as Traefik does for ELMO. */
export const PROXIED = "127.0.0.1:8183";
export const PROXY = "127.0.0.1:8184";
/** The edition for models of the gravity field. */
export const GEM = "127.0.0.1:8187";
/** Stands in for ERNIE. */
export const ERNIE = "127.0.0.1:8185";

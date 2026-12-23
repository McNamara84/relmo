import { defineConfig, devices } from "@playwright/test";

import { CONFIGURED, ERNIE, GEM, NO_KEY, PROXY, PROXIED } from "./addresses.mjs";

const root = new URL("../..", import.meta.url).pathname;
// Lists from an earlier run would hide what has changed in the answers of ERNIE.
const EMPTY_STORAGE = `node -e "fs.rmSync(process.env.RELMO_STORAGE_DIR, { recursive: true, force: true })"`;
const server = (address, env) => ({
  command: `${EMPTY_STORAGE} && cargo run --quiet --locked --package relmo-server`,
  cwd: root,
  url: `http://${address}/api/v2/general/alive`,
  env: {
    RELMO_LISTEN: address,
    RUST_LOG: "warn",
    RELMO_STORAGE_DIR: `target/e2e-storage/${address.replace(":", "-")}`,
    RELMO_FETCH_LISTS: "false",
    ERNIE_URL: `http://${ERNIE}/ernie`,
    ERNIE_API_KEY: "test-key",
    SIMULATE_EMAIL: "true",
    XML_SUBMIT_ADDRESS: "curators@example.org",
    FEEDBACK_ADDRESS: "feedback@example.org",
    // All tests come from one address and do not hesitate.
    SUBMIT_MIN_INTERACTION_SECONDS: "0",
    FEEDBACK_MIN_INTERACTION_SECONDS: "0",
    SUBMIT_RATE_LIMIT: "10000",
    FEEDBACK_MAX_SUBMISSIONS: "10000",
    ...env,
  },
  timeout: 180_000,
});

// Set this where Playwright cannot download its own browser.
const chromium = { launchOptions: { executablePath: process.env.RELMO_CHROMIUM || undefined } };

export default defineConfig({
  testDir: ".",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  reporter: process.env.CI ? [["github"], ["list"]] : "list",
  outputDir: "../../test-results",
  use: {
    baseURL: `http://${CONFIGURED}/relmo/`,
    locale: "en-GB",
  },
  projects: [
    { name: "desktop", use: { ...devices["Desktop Chrome"], ...chromium, viewport: { width: 1280, height: 900 } } },
    { name: "phone", use: { ...devices["Pixel 7"], ...chromium } },
    { name: "firefox", use: { ...devices["Desktop Firefox"], viewport: { width: 1280, height: 900 } } },
    { name: "safari", use: { ...devices["Desktop Safari"], viewport: { width: 1280, height: 900 } } },
    { name: "iphone", use: { ...devices["iPhone 15"] } },
  ],
  // One build, four ways to run it.
  webServer: [
    { command: `node ernie.mjs ${ERNIE}`, url: `http://${ERNIE}/ernie/api/v1/languages/elmo` },
    server(CONFIGURED, { RELMO_BASE_PATH: "/relmo", GOOGLE_MAPS_API_KEY: "test-key", RELMO_GEM_URL: "/relmo-gem/" }),
    server(NO_KEY, { RELMO_BASE_PATH: "/relmo" }),
    server(GEM, { RELMO_BASE_PATH: "/relmo-gem", RELMO_VARIANT: "gem", INSTANCE_TITLE: "RELMO for ICGEM" }),
    server(PROXIED, { RELMO_VARIANT: "msl", INSTANCE_TITLE: "RELMO for MSL" }),
    { command: `node proxy.mjs ${PROXY} ${PROXIED} /relmo-msl`, url: `http://${PROXY}/relmo-msl/` },
  ],
});

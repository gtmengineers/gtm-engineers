// Screen walks against the built server (e2e/): WebKit (closest to the Mac app's web view) and Chromium. Each spec
// file starts its own app (e2e/stack.mjs) on a fresh data folder and Postgres, so files run one at a time.
//   npm run check:walk      first run, chat, reload, restart, every route
//   npm run check:faults    the app killed mid-answer, double Send, network off
import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "e2e",
  testMatch: /.*\.spec\.ts/,
  workers: 1,
  fullyParallel: false,
  retries: 0,
  timeout: 10 * 60_000,
  expect: { timeout: 20_000 },
  reporter: [["list"], ["json", { outputFile: "e2e-results/results.json" }]],
  outputDir: "e2e-results/artifacts",
  use: { viewport: { width: 1456, height: 900 }, trace: "retain-on-failure", screenshot: "only-on-failure", actionTimeout: 20_000 },
  projects: [
    { name: "webkit", use: { ...devices["Desktop Safari"], viewport: { width: 1456, height: 900 } } },
    { name: "chromium", use: { ...devices["Desktop Chrome"], viewport: { width: 1456, height: 900 } } },
  ],
});

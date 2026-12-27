// Vectors for setupReport / envExample (pipeline/ops/setup.ts). Run from .pa-ref:
//   ./node_modules/.bin/tsx <abs path>/gen-setup.mts > <abs path>/setup.json
const S = await import(process.cwd() + "/pipeline/ops/setup.ts");
const envs: Record<string, string | undefined>[] = [
  {},
  { TREG_TOKEN: "x" },
  { APP_URL: "https://a", POSTGRES_PASSWORD: "p", ADMIN_EMAILS: "a@b.c", MAIL_MODE: "live", RESEND_API_KEY: "r" },
  { DATABASE_URL: "postgres://x", APP_URL: " ", MAIL_MODE: "live", SMTP_URL: "smtp://x", ADMIN_EMAILS: "a@b.c" },
  { MAIL_MODE: "live", ANTHROPIC_API_KEY: "k", PROVIDERS_LIVE: "ai, data", PAID_CALLS_APPROVED: "yes", TREG_TOKEN: "t", COMPOSIO_API_KEY: "c" },
  { ANTHROPIC_API_KEY: "k", PROVIDERS_LIVE: "ai", PAID_CALLS_APPROVED: "no", COMPUTERS: "docker", DOCKER_SOCKET: "/s", GOOGLE_CLIENT_ID: "g", GOOGLE_CLIENT_SECRET: "s", NANGO_SECRET_KEY: "n", GOOGLE_ADS_DEVELOPER_TOKEN: "d" },
  { COMPUTERS: "docker", DAYTONA_API_KEY: "d", PROVIDERS_LIVE: "computers", PAID_CALLS_APPROVED: "yes" },
  { DAYTONA_API_KEY: "d", PROVIDERS_LIVE: "computers", PAID_CALLS_APPROVED: "yes" },
];
console.log(JSON.stringify({ settings: S.SETTINGS, cases: envs.map((env) => ({ env, report: S.setupReport(env) })), envExample: S.envExample() }, null, 1));

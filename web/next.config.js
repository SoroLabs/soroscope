/** @type {import('next').NextConfig} */
const { execSync } = require("child_process");
const pkg = require("./package.json");
const isProd = process.env.NODE_ENV === "production";

// Fail clearly at build/start when public env vars are missing or malformed (#1600).
const { validatePublicEnv, formatEnvErrors } = require("./lib/env");
const envValidation = validatePublicEnv(process.env);
if (!envValidation.ok) {
  throw new Error(formatEnvErrors(envValidation.errors));
}

/**
 * Build metadata exposed to the client bundle (shown in the diagnostics
 * footer). CI sets GITHUB_SHA; local builds fall back to git; other build
 * environments can override with NEXT_PUBLIC_BUILD_COMMIT.
 */
function resolveBuildCommit() {
  if (process.env.NEXT_PUBLIC_BUILD_COMMIT) {
    return process.env.NEXT_PUBLIC_BUILD_COMMIT;
  }
  if (process.env.GITHUB_SHA) {
    return process.env.GITHUB_SHA.slice(0, 7);
  }
  try {
    return execSync("git rev-parse --short HEAD", {
      stdio: ["ignore", "pipe", "ignore"],
    })
      .toString()
      .trim();
  } catch {
    return "unknown";
  }
}

const buildInfoEnv = {
  NEXT_PUBLIC_APP_VERSION: process.env.NEXT_PUBLIC_APP_VERSION || pkg.version,
  NEXT_PUBLIC_BUILD_COMMIT: resolveBuildCommit(),
  NEXT_PUBLIC_BUILD_TIME:
    process.env.NEXT_PUBLIC_BUILD_TIME || new Date().toISOString(),
};

/**
 * Content-Security-Policy for the Pages-router dashboard.
 *
 * The app (Next.js Pages router) injects an inline bootstrap script and
 * styled-jsx `<style>` blocks, and power users can point the UI at custom
 * self-hosted RPC / indexer endpoints, so `'unsafe-inline'` script+style and
 * `https:` connect-src are required to avoid breaking those flows. The CSP
 * still hardens the app: it blocks third-party script origins, `object`/`embed`
 * payloads, clickjacking (`frame-ancestors`) and form POST targets, and is
 * combined with `X-Frame-Options` / `X-Content-Type-Options` under.
 */
function buildContentSecurityPolicy() {
  const directives = [
    "default-src 'self'",
    "base-uri 'self'",
    "object-src 'none'",
    "frame-src 'none'",
    "frame-ancestors 'none'",
    "form-action 'self'",
    "script-src 'self' 'unsafe-inline' 'unsafe-eval'",
    "style-src 'self' 'unsafe-inline'",
    "img-src 'self' data: blob: https://stellar.creit.tech https://grainy-gradients.vercel.app",
    "font-src 'self' data:",
    "connect-src 'self' https: wss: ws: http://localhost:*",
    "worker-src 'self' blob:",
    "manifest-src 'self'",
  ];
  if (isProd) {
    directives.push("upgrade-insecure-requests");
  }
  return directives.join("; ");
}

const securityHeaders = [
  {
    key: "Content-Security-Policy",
    value: buildContentSecurityPolicy(),
  },
  {
    key: "X-Frame-Options",
    value: "DENY",
  },
  {
    key: "X-Content-Type-Options",
    value: "nosniff",
  },
  {
    key: "Referrer-Policy",
    value: "strict-origin-when-cross-origin",
  },
  {
    key: "Permissions-Policy",
    value: "camera=(), microphone=(), geolocation=()",
  },
  ...(isProd
    ? [
        {
          key: "Strict-Transport-Security",
          value: "max-age=31536000; includeSubDomains",
        },
      ]
    : []),
];

/** @type {import('next').NextConfig} */
const nextConfig = {
  reactStrictMode: true,
  env: buildInfoEnv,
  transpilePackages: ["@creit.tech/stellar-wallets-kit"],
  experimental: {
    optimizePackageImports: [
      "lucide-react",
      "framer-motion",
      "recharts",
      "mermaid",
      "reactflow",
    ],
  },
  webpack: (config, { isServer }) => {
    if (!isServer) {
      config.resolve.fallback = {
        ...config.resolve.fallback,
        fs: false,
        net: false,
        tls: false,
      };
    }
    return config;
  },
  async headers() {
    return [
      {
        source: "/:path*",
        headers: securityHeaders,
      },
    ];
  },
};

module.exports = nextConfig;

/**
 * Build metadata for the diagnostics footer.
 *
 * Plain CommonJS so it can be unit tested with `node --test`; the values are
 * injected at build time by next.config.js (version, commit, build time).
 */

const UNKNOWN = 'unknown';
const FALLBACK_VERSION = 'dev';

/** Normalise raw env values into a complete build info object. */
function normalizeBuildInfo(env = {}) {
  const read = (value, fallback) => {
    const trimmed = typeof value === 'string' ? value.trim() : '';
    return trimmed === '' ? fallback : trimmed;
  };

  return {
    version: read(env.NEXT_PUBLIC_APP_VERSION, FALLBACK_VERSION),
    commit: read(env.NEXT_PUBLIC_BUILD_COMMIT, UNKNOWN),
    buildTime: read(env.NEXT_PUBLIC_BUILD_TIME, UNKNOWN),
    environment: read(env.NODE_ENV, 'development'),
  };
}

/** Read the build metadata that next.config.js inlined into the bundle. */
function getBuildInfo() {
  return normalizeBuildInfo({
    NEXT_PUBLIC_APP_VERSION: process.env.NEXT_PUBLIC_APP_VERSION,
    NEXT_PUBLIC_BUILD_COMMIT: process.env.NEXT_PUBLIC_BUILD_COMMIT,
    NEXT_PUBLIC_BUILD_TIME: process.env.NEXT_PUBLIC_BUILD_TIME,
    NODE_ENV: process.env.NODE_ENV,
  });
}

/** Plain-text diagnostics block copied from the footer for bug reports. */
function formatDiagnostics(info = {}) {
  const read = (value) => {
    const trimmed = typeof value === 'string' ? value.trim() : '';
    return trimmed === '' ? UNKNOWN : trimmed;
  };

  return [
    'SoroScope diagnostics',
    `version: ${read(info.version)}`,
    `commit: ${read(info.commit)}`,
    `built: ${read(info.buildTime)}`,
    `environment: ${read(info.environment)}`,
    `network: ${read(info.network)}`,
    `apiBaseUrl: ${read(info.apiBaseUrl)}`,
    `pageUrl: ${read(info.pageUrl)}`,
  ].join('\n');
}

module.exports = {
  UNKNOWN,
  FALLBACK_VERSION,
  normalizeBuildInfo,
  getBuildInfo,
  formatDiagnostics,
};

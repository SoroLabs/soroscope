export declare const UNKNOWN: string;
export declare const FALLBACK_VERSION: string;

export interface BuildInfo {
  version: string;
  commit: string;
  buildTime: string;
  environment: string;
}

export interface DiagnosticsInfo extends BuildInfo {
  network?: string;
  apiBaseUrl?: string;
  pageUrl?: string;
}

export declare const normalizeBuildInfo: (
  env?: Record<string, string | undefined>
) => BuildInfo;

export declare const getBuildInfo: () => BuildInfo;

export declare const formatDiagnostics: (
  info?: Partial<DiagnosticsInfo>
) => string;

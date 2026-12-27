export declare const DEFAULT_DEV_API_URL: string;
export declare const REQUIRED_PROD_ENV: string[];
export declare const URL_ENV: string[];

export interface EnvValidationResult {
  ok: boolean;
  errors: string[];
  warnings: string[];
}

export declare function isHttpUrl(value: unknown): boolean;
export declare function validatePublicEnv(
  env?: Record<string, string | undefined>,
  options?: { mode?: string },
): EnvValidationResult;
export declare function formatEnvErrors(errors: string[]): string;
export declare function assertValidPublicEnv(
  env?: Record<string, string | undefined>,
  options?: { mode?: string },
): EnvValidationResult;

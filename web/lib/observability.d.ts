export const REDACTED: string;

export interface ObservabilityEnv {
  NEXT_PUBLIC_OBSERVABILITY_ENABLED?: string;
  NEXT_PUBLIC_OBSERVABILITY_URL?: string;
  NEXT_PUBLIC_APP_VERSION?: string;
  [key: string]: string | undefined;
}

export interface ObservabilityEvent {
  type: string;
  [key: string]: unknown;
}

export interface ObservabilityOptions {
  env?: ObservabilityEnv;
  fetchImpl?: typeof fetch;
  logger?: Pick<Console, "info">;
  onEvent?: (event: ObservabilityEvent) => void;
  performanceImpl?: Performance;
  PerformanceObserverImpl?: typeof PerformanceObserver;
  windowImpl?: Window;
  maxStackLines?: number;
  send?: (event: ObservabilityEvent) => unknown;
}

export function isObservabilityEnabled(env?: ObservabilityEnv): boolean;
export function getObservabilityEndpoint(env?: ObservabilityEnv): string;
export function redactString(value: string): string;
export function redactObservabilityData<T>(value: T): T;
export function rateMetric(name: string, value: number): string;
export function sendObservabilityEvent(
  event: ObservabilityEvent,
  options?: ObservabilityOptions
): Promise<boolean>;
export function observeWebVitals(options?: ObservabilityOptions): () => void;
export function initErrorReporting(options?: ObservabilityOptions): () => void;
export function initObservability(options?: ObservabilityOptions): () => void;

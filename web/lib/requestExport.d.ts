export const DEFAULT_API_BASE_URL: string;
export const REDACTED: string;

export interface SimulationInputs {
  [name: string]: string | number | boolean;
}

export interface SimulationRequestOptions {
  baseUrl?: string;
  contractId?: string;
  functionName?: string;
  inputs?: SimulationInputs;
  wasmBytes?: string | null;
}

export interface SimulationRequest {
  method: string;
  url: string;
  headers: Record<string, string>;
  payload: {
    contract_id?: string;
    wasm_bytes?: string;
    function_name: string;
    args: string[];
  };
}

export function normalizeBaseUrl(baseUrl?: string): string;
export function serializeInputs(inputs?: SimulationInputs): string[];
export function buildSimulationRequest(options?: SimulationRequestOptions): SimulationRequest;
export function sanitizeHeaders(headers?: Record<string, string>): Record<string, string>;
export function formatRequestJson(request?: SimulationRequest): string;
export function buildCurlCommand(
  request?: SimulationRequest,
  extraHeaders?: Record<string, string>
): string;

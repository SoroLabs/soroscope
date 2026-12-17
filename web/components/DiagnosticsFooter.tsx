"use client";

import React, { useEffect, useMemo, useState } from "react";
import { useOptionalNetwork } from "../context/NetworkContext";
import { API_URL, getApiBaseUrl } from "../lib/api";
import { formatDiagnostics, getBuildInfo } from "../lib/buildInfo";
import { CopyButton } from "./CopyButton";

/**
 * Footer bar showing the running build (version + commit), the selected
 * network and the active API base URL, with a copyable diagnostics block for
 * bug reports and support.
 */
export function DiagnosticsFooter() {
  const network = useOptionalNetwork();
  const networkId = network?.networkId ?? "unknown";
  const buildInfo = useMemo(() => getBuildInfo(), []);
  // Start from the build-time API URL so the first client render matches the
  // server render, then pick up a custom indexer saved in LocalStorage.
  const [apiBaseUrl, setApiBaseUrl] = useState(API_URL);

  useEffect(() => {
    setApiBaseUrl(getApiBaseUrl());
  }, [networkId]);

  const diagnostics = useMemo(
    () =>
      formatDiagnostics({
        ...buildInfo,
        network: networkId,
        apiBaseUrl,
        pageUrl:
          typeof window !== "undefined"
            ? window.location.origin + window.location.pathname
            : "",
      }),
    [buildInfo, networkId, apiBaseUrl]
  );

  return (
    <footer className="mt-auto flex flex-wrap items-center justify-between gap-2 border-t border-slate-800 bg-slate-950/60 px-4 py-2 text-xs text-slate-500">
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        <span>
          SoroScope v{buildInfo.version} ({buildInfo.commit})
        </span>
        <span>Network: {networkId}</span>
        <span className="max-w-[240px] truncate" title={apiBaseUrl}>
          API: {apiBaseUrl}
        </span>
      </div>
      <CopyButton
        text={diagnostics}
        label="Copy diagnostics"
        variant="ghost"
        iconSize={14}
      />
    </footer>
  );
}

'use client';

/**
 * Opt-in telemetry/debug panel (#1585).
 *
 * Lists recent API requests, responses, errors and WebSocket status changes
 * from the in-memory debug log, with copy-to-clipboard export. Everything is
 * redacted before it is stored, and again when exported.
 *
 * Availability: disabled entirely with NEXT_PUBLIC_DEBUG_PANEL=off; allowed by
 * default outside production, and in production only with
 * NEXT_PUBLIC_DEBUG_PANEL=on. Even when allowed it stays hidden until the
 * user opts in with `?debug=1` (remembered) or Ctrl+Shift+D; `?debug=0` opts
 * out again.
 */

import React, { useCallback, useEffect, useState, useSyncExternalStore } from 'react';
import { Bug, Copy, Trash2, X } from 'lucide-react';
import {
  debugEventLog,
  debugPanelEnv,
  exportDebugEvents,
  isDebugPanelAllowed,
  isDebugPanelOptedIn,
  setDebugPanelOptIn,
  type DebugEvent,
} from '../lib/debugEvents';

function browserStorage(): Storage | null {
  try {
    return typeof window !== 'undefined' ? window.localStorage : null;
  } catch {
    return null;
  }
}

const EMPTY: DebugEvent[] = [];

function useDebugEvents(): DebugEvent[] {
  return useSyncExternalStore(
    (onChange) => debugEventLog.subscribe(onChange),
    () => debugEventLog.list(),
    () => EMPTY,
  );
}

function summarize(event: DebugEvent): string {
  if (event.type === 'ws') {
    const code = event.code !== undefined ? ` (code ${String(event.code)})` : '';
    return `${String(event.status)}${code} ${String(event.url ?? '')}`;
  }
  const status = event.status !== undefined ? ` → ${String(event.status)}` : '';
  const duration = event.durationMs !== undefined ? ` in ${String(event.durationMs)} ms` : '';
  const message = event.message ? ` — ${String(event.message)}` : '';
  return `${String(event.method ?? '')} ${String(event.url ?? '')}${status}${duration}${message}`.trim();
}

const TYPE_STYLES: Record<string, string> = {
  request: 'text-sky-300',
  response: 'text-emerald-300',
  error: 'text-red-300',
  ws: 'text-violet-300',
};

export function DebugPanel() {
  const [allowed] = useState(() => isDebugPanelAllowed(debugPanelEnv()));
  const [optedIn, setOptedIn] = useState(false);
  const [open, setOpen] = useState(false);
  const [copied, setCopied] = useState<'idle' | 'copied' | 'failed'>('idle');
  const events = useDebugEvents();

  useEffect(() => {
    if (!allowed || typeof window === 'undefined') return;
    setOptedIn(isDebugPanelOptedIn(browserStorage(), window.location.search));

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.ctrlKey && event.shiftKey && event.key.toLowerCase() === 'd') {
        event.preventDefault();
        setOptedIn(true);
        setDebugPanelOptIn(browserStorage(), true);
        setOpen((value) => !value);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [allowed]);

  const copy = useCallback(async () => {
    try {
      await navigator.clipboard.writeText(
        exportDebugEvents(debugEventLog.list(), {
          userAgent: typeof navigator !== 'undefined' ? navigator.userAgent : undefined,
          page: typeof window !== 'undefined' ? window.location.pathname : undefined,
        }),
      );
      setCopied('copied');
    } catch {
      setCopied('failed');
    }
    window.setTimeout(() => setCopied('idle'), 2000);
  }, []);

  const disable = useCallback(() => {
    setDebugPanelOptIn(browserStorage(), false);
    setOptedIn(false);
    setOpen(false);
  }, []);

  if (!allowed || !optedIn) return null;

  if (!open) {
    return (
      <button
        type="button"
        onClick={() => setOpen(true)}
        aria-label={`Open debug panel (${events.length} recent events)`}
        className="fixed bottom-4 left-4 z-[90] flex items-center gap-1.5 rounded-full border border-slate-700 bg-slate-900/90 px-3 py-1.5 text-xs text-slate-200 shadow-lg hover:bg-slate-800"
      >
        <Bug className="h-3.5 w-3.5" aria-hidden="true" />
        Debug <span className="text-slate-400">{events.length}</span>
      </button>
    );
  }

  return (
    <section
      role="dialog"
      aria-label="Debug panel"
      className="fixed bottom-4 left-4 z-[90] flex max-h-[60vh] w-[min(36rem,calc(100vw-2rem))] flex-col overflow-hidden rounded-xl border border-slate-700 bg-slate-950/95 text-xs text-slate-200 shadow-2xl"
    >
      <header className="flex items-center justify-between gap-2 border-b border-slate-800 px-3 py-2">
        <span className="flex items-center gap-1.5 font-semibold">
          <Bug className="h-3.5 w-3.5" aria-hidden="true" /> Recent events
          <span className="font-normal text-slate-500">
            ({events.length}/{debugEventLog.capacity}, secrets redacted)
          </span>
        </span>
        <span className="flex items-center gap-1">
          <button type="button" onClick={copy} className="flex items-center gap-1 rounded px-2 py-1 hover:bg-slate-800">
            <Copy className="h-3.5 w-3.5" aria-hidden="true" />
            {copied === 'copied' ? 'Copied' : copied === 'failed' ? 'Copy failed' : 'Copy'}
          </button>
          <button
            type="button"
            onClick={() => debugEventLog.clear()}
            aria-label="Clear events"
            className="rounded p-1 hover:bg-slate-800"
          >
            <Trash2 className="h-3.5 w-3.5" />
          </button>
          <button type="button" onClick={disable} className="rounded px-2 py-1 text-slate-400 hover:bg-slate-800">
            Turn off
          </button>
          <button type="button" onClick={() => setOpen(false)} aria-label="Close debug panel" className="rounded p-1 hover:bg-slate-800">
            <X className="h-3.5 w-3.5" />
          </button>
        </span>
      </header>
      <ol className="flex-1 overflow-y-auto font-mono" aria-live="polite">
        {events.length === 0 && <li className="px-3 py-4 text-center text-slate-500">No events yet.</li>}
        {[...events].reverse().map((event) => (
          <li key={event.id} className="flex gap-2 border-b border-slate-900 px-3 py-1.5">
            <time className="shrink-0 text-slate-500" dateTime={event.time}>
              {event.time.slice(11, 23)}
            </time>
            <span className={`w-16 shrink-0 uppercase ${TYPE_STYLES[event.type] ?? 'text-slate-300'}`}>{event.type}</span>
            <span className="min-w-0 break-all">{summarize(event)}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}

export default DebugPanel;

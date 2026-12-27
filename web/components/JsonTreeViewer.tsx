'use client';

import React, { useMemo, useState } from 'react';
import type { DiffKind, JsonDiffEntry } from '../lib/resultDiff';

interface JsonTreeViewerProps {
  entries: JsonDiffEntry[];
  truncated?: boolean;
  initialVisibleCount?: number;
}

const KIND_STYLES: Record<DiffKind, { row: string; badge: string; symbol: string; label: string }> = {
  added: {
    row: 'bg-emerald-950/40 border-l-2 border-emerald-400 text-emerald-200',
    badge: 'bg-emerald-900/70 text-emerald-200 border-emerald-600',
    symbol: '+',
    label: 'Added',
  },
  removed: {
    row: 'bg-red-950/40 border-l-2 border-red-400 text-red-200',
    badge: 'bg-red-900/70 text-red-200 border-red-600',
    symbol: '-',
    label: 'Removed',
  },
  changed: {
    row: 'bg-amber-950/40 border-l-2 border-amber-400 text-amber-200',
    badge: 'bg-amber-900/70 text-amber-200 border-amber-600',
    symbol: '~',
    label: 'Changed',
  },
  unchanged: {
    row: 'bg-transparent border-l-2 border-transparent text-[#8b949e]',
    badge: 'bg-slate-800 text-slate-300 border-slate-600',
    symbol: '=',
    label: 'Unchanged',
  },
};

function formatPreviewValue(value: unknown): string {
  if (value === undefined) return 'undefined';
  if (typeof value === 'string') {
    const quoted = JSON.stringify(value);
    return quoted.length > 160 ? `${quoted.slice(0, 157)}..."` : quoted;
  }
  try {
    const serialized = JSON.stringify(value);
    if (!serialized) return String(value);
    return serialized.length > 160 ? `${serialized.slice(0, 157)}...` : serialized;
  } catch {
    return String(value);
  }
}

export function JsonTreeViewer({
  entries,
  truncated = false,
  initialVisibleCount = 100,
}: JsonTreeViewerProps) {
  const [changesOnly, setChangesOnly] = useState(true);
  const [visibleCount, setVisibleCount] = useState(initialVisibleCount);

  const filteredEntries = useMemo(
    () => (changesOnly ? entries.filter((e) => e.kind !== 'unchanged') : entries),
    [entries, changesOnly],
  );

  const displayedEntries = useMemo(
    () => filteredEntries.slice(0, visibleCount),
    [filteredEntries, visibleCount],
  );

  const hasMore = visibleCount < filteredEntries.length;

  return (
    <div className="rounded-md border border-[#30363d] bg-[#0d1117] font-mono text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[#30363d] px-3 py-2">
        <span className="text-[#8b949e]">
          Showing {displayedEntries.length} of {filteredEntries.length} field
          {filteredEntries.length === 1 ? '' : 's'}
        </span>
        <label className="inline-flex cursor-pointer items-center gap-1.5 text-[#c9d1d9]">
          <input
            type="checkbox"
            checked={changesOnly}
            onChange={(e) => {
              setChangesOnly(e.target.checked);
              setVisibleCount(initialVisibleCount);
            }}
            className="accent-cyan-400"
          />
          <span>Changes only</span>
        </label>
      </div>

      {displayedEntries.length === 0 ? (
        <div className="px-3 py-4 text-center text-[#8b949e]">
          {changesOnly ? 'No differences detected.' : 'No fields to display.'}
        </div>
      ) : (
        <div className="max-h-80 overflow-auto divide-y divide-[#21262d]">
          {displayedEntries.map((entry, idx) => {
            const style = KIND_STYLES[entry.kind];
            return (
              <div
                key={`${entry.path}-${idx}`}
                className={`flex flex-wrap items-start gap-2 px-3 py-1.5 ${style.row}`}
              >
                <span
                  className={`inline-flex h-4 w-4 shrink-0 items-center justify-center rounded border text-[10px] font-bold ${style.badge}`}
                  aria-label={style.label}
                  title={style.label}
                >
                  {style.symbol}
                </span>
                <span className="font-semibold text-[#c9d1d9] break-all">
                  {entry.path || '(root)'}
                </span>
                <span className="text-[#8b949e]">:</span>
                {entry.kind === 'changed' ? (
                  <span className="flex flex-wrap items-center gap-1.5 break-all">
                    <span className="line-through text-red-300">
                      {formatPreviewValue(entry.before)}
                    </span>
                    <span className="text-[#8b949e]">→</span>
                    <span className="text-emerald-300">{formatPreviewValue(entry.after)}</span>
                  </span>
                ) : entry.kind === 'removed' ? (
                  <span className="line-through text-red-300 break-all">
                    {formatPreviewValue(entry.before)}
                  </span>
                ) : (
                  <span className="break-all">{formatPreviewValue(entry.after)}</span>
                )}
              </div>
            );
          })}
        </div>
      )}

      {(hasMore || truncated) && (
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[#30363d] px-3 py-2 text-[11px] text-[#8b949e]">
          <span>
            {truncated
              ? 'Large payload truncated to keep UI responsive.'
              : `${filteredEntries.length - visibleCount} more entries hidden.`}
          </span>
          {hasMore && (
            <button
              type="button"
              onClick={() => setVisibleCount((prev) => prev + initialVisibleCount)}
              className="rounded border border-[#30363d] bg-[#161b22] px-2 py-0.5 text-cyan-400 hover:border-cyan-500/60"
            >
              Load more
            </button>
          )}
        </div>
      )}
    </div>
  );
}

'use client';

import React, { useEffect, useMemo, useState, useCallback, useRef } from 'react';
import clsx from 'clsx';
import {
  ExternalLink,
  Loader2,
  Download,
  Search,
  ArrowUp,
  ArrowDown,
  ArrowUpDown,
  RotateCcw,
  X,
} from 'lucide-react';
import type { TransactionStatus } from '../lib/sorobantypes';
import { paginate } from '../lib/paginationUtils';
import { computeVirtualWindow } from '../lib/virtualList';
import {
  DEFAULT_TRANSACTION_FILTER,
  filterTransactions,
  type TransactionFilter,
} from '../lib/transactionFilters';
import {
  DEFAULT_HISTORY_FILTERS,
  buildReplayPayload,
  clearSessionHistoryFilters,
  loadSessionHistoryFilters,
  saveReplayPayload,
  saveSessionHistoryFilters,
  type HistoryFilters,
  type HistoryRecordLike,
  type ReplaySimulationPayload,
} from '../lib/historyStorage';
import { CopyButton } from './CopyButton';
import { exportTransactionsToCsv, exportReport } from '../lib/exportReport';
import { exportTransactionsToCsv, type TransactionHistoryRow } from '../lib/exportReport';
import { useInfiniteScroll } from '../hooks/useInfiniteScroll';

const PER_PAGE = 10;
const PAGE_SIZE_OPTIONS = [10, 25, 50, 100] as const;
// Above this many rows in infinite-scroll mode the table is windowed (#1598).
const VIRTUALIZE_AFTER = 100;
const VIRTUAL_ROW_HEIGHT = 44;
const VIRTUAL_VIEWPORT_HEIGHT = 480;
const VIRTUAL_OVERSCAN = 6;

type SortKey = 'timestamp' | 'fee' | 'status';
type SortDirection = 'asc' | 'desc';

const STATUS_ORDER: Record<TransactionStatus, number> = {
  success: 0,
  pending: 1,
  failed: 2,
};

function statusBadge(status: TransactionStatus) {
  const style =
    status === 'success'
      ? 'border-emerald-500/50 bg-emerald-500/10 text-emerald-200'
      : status === 'failed'
        ? 'border-red-500/50 bg-red-500/10 text-red-200'
        : 'border-yellow-500/50 bg-yellow-500/10 text-yellow-200';

  const label = status === 'success' ? 'Success' : status === 'failed' ? 'Failed' : 'Pending';

  return (
    <span
      className={clsx(
        'inline-flex items-center rounded-full border px-2 py-0.5 text-[11px] font-semibold',
        style,
      )}
    >
      {label}
    </span>
  );
}

function SortableHeader({
  label,
  sortKey,
  activeKey,
  direction,
  onSort,
  className,
}: {
  label: string;
  sortKey: SortKey;
  activeKey: SortKey | null;
  direction: SortDirection;
  onSort: (key: SortKey) => void;
  className?: string;
}) {
  const isActive = activeKey === sortKey;
  const Icon = !isActive ? ArrowUpDown : direction === 'asc' ? ArrowUp : ArrowDown;

  return (
    <th scope="col" className={clsx('px-4 py-3 text-left', className)}>
      <button
        type="button"
        onClick={() => onSort(sortKey)}
        aria-label={`Sort by ${label}`}
        aria-sort={isActive ? (direction === 'asc' ? 'ascending' : 'descending') : 'none'}
        className={clsx(
          'inline-flex items-center gap-1 text-xs font-semibold uppercase tracking-wide transition-colors',
          isActive ? 'text-cyan-400' : 'text-[#8b949e] hover:text-[#c9d1d9]',
        )}
      >
        {label}
        <Icon className="h-3 w-3" />
      </button>
    </th>
  );
}

function PaginationButton({
  children,
  active,
  disabled,
  onClick,
}: {
  children: React.ReactNode;
  active?: boolean;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled}
      className={clsx(
        'min-w-[32px] rounded border px-2.5 py-1.5 text-xs font-medium transition-colors',
        active
          ? 'border-cyan-500/50 bg-cyan-500/10 text-cyan-400'
          : 'border-[#30363d] bg-[#161b22] text-[#8b949e] hover:border-[#8b949e] hover:text-[#c9d1d9]',
        disabled && 'cursor-not-allowed opacity-40',
      )}
    >
      {children}
    </button>
  );
}

function SkeletonRow() {
  return (
    <tr className="animate-pulse">
      <td className="px-4 py-3">
        <div className="h-4 w-64 rounded bg-slate-800" />
      </td>
      <td className="px-4 py-3">
        <div className="h-4 w-20 rounded bg-slate-800" />
      </td>
      <td className="px-4 py-3">
        <div className="h-5 w-16 rounded-full bg-slate-800" />
      </td>
      <td className="px-4 py-3">
        <div className="h-4 w-24 rounded bg-slate-800" />
      </td>
      <td className="px-4 py-3">
        <div className="h-4 w-16 rounded bg-slate-800" />
      </td>
      <td className="px-4 py-3">
        <div className="h-4 w-12 rounded bg-slate-800" />
      </td>
    </tr>
  );
}

function getVisiblePageNumbers(currentPage: number, totalPages: number): (number | 'ellipsis')[] {
  if (totalPages <= 7) {
    return Array.from({ length: totalPages }, (_, i) => i + 1);
  }
  const pages: (number | 'ellipsis')[] = [1];
  const start = Math.max(2, currentPage - 1);
  const end = Math.min(totalPages - 1, currentPage + 1);
  if (start > 2) pages.push('ellipsis');
  for (let p = start; p <= end; p++) pages.push(p);
  if (end < totalPages - 1) pages.push('ellipsis');
  pages.push(totalPages);
  return pages;
}

interface TransactionHistoryTableProps {
  transactions: HistoryRecordLike[];
  loading?: boolean;
  /** Whether to use Infinite Scroll pagination for event logs (default: true). */
  enableInfiniteScroll?: boolean;
  /** Active status/function-name filter. Must be memoized by the caller (e.g. via useMemo). */
  filter?: TransactionFilter;
  /** Called when the status filter changes. Should be memoized by the caller (e.g. via useCallback). */
  onStatusFilterChange?: (status: TransactionStatus | 'all') => void;
  /** Called when the function-name filter changes. Should be memoized by the caller (e.g. via useCallback). */
  onFunctionFilterChange?: (functionName: string) => void;
  /** Called when the user clicks "Replay simulation" to prefill the simulation form. */
  onReplaySimulation?: (payload: ReplaySimulationPayload) => void;
}

export function TransactionHistoryTable({
  transactions,
  loading = false,
  enableInfiniteScroll = true,
  filter,
  onStatusFilterChange,
  onFunctionFilterChange,
  onReplaySimulation,
}: TransactionHistoryTableProps) {
  const [sessionFilters, setSessionFilters] = useState<HistoryFilters>(() =>
    loadSessionHistoryFilters(),
  );
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState<number>(PER_PAGE);
  const [visibleLimit, setVisibleLimit] = useState(PER_PAGE);
  const [isFetchingMore, setIsFetchingMore] = useState(false);
  const [isInfiniteMode, setIsInfiniteMode] = useState(enableInfiniteScroll);
  const [tableScrollTop, setTableScrollTop] = useState(0);
  const tableScrollRef = useRef<HTMLDivElement | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [sortKey, setSortKey] = useState<SortKey | null>(null);
  const [sortDirection, setSortDirection] = useState<SortDirection>('desc');

  const isStatusControlled = Boolean(filter && onStatusFilterChange);
  const isFunctionControlled = Boolean(filter && onFunctionFilterChange);

  const activeFilter: HistoryFilters = useMemo(
    () => ({
      status: isStatusControlled
        ? (filter?.status ?? DEFAULT_TRANSACTION_FILTER.status)
        : sessionFilters.status,
      functionName: isFunctionControlled
        ? (filter?.functionName ?? DEFAULT_TRANSACTION_FILTER.functionName)
        : sessionFilters.functionName,
      contract: sessionFilters.contract,
      dateFrom: sessionFilters.dateFrom,
      dateTo: sessionFilters.dateTo,
      searchQuery: sessionFilters.searchQuery,
    }),
    [isStatusControlled, isFunctionControlled, filter, sessionFilters],
  );

  // Persist session filter changes so filters survive navigation within the session.
  useEffect(() => {
    saveSessionHistoryFilters(sessionFilters);
  }, [sessionFilters]);

  const updateSessionFilter = useCallback(
    <K extends keyof HistoryFilters>(key: K, value: HistoryFilters[K]) => {
      setSessionFilters((prev) => ({ ...prev, [key]: value }));
    },
    [],
  );

  const handleStatusChange = useCallback(
    (nextStatus: TransactionStatus | 'all') => {
      updateSessionFilter('status', nextStatus);
      onStatusFilterChange?.(nextStatus);
    },
    [updateSessionFilter, onStatusFilterChange],
  );

  const handleFunctionChange = useCallback(
    (nextFn: string) => {
      updateSessionFilter('functionName', nextFn);
      onFunctionFilterChange?.(nextFn);
    },
    [updateSessionFilter, onFunctionFilterChange],
  );

  const handleClearFilters = useCallback(() => {
    setSessionFilters({ ...DEFAULT_HISTORY_FILTERS });
    clearSessionHistoryFilters();
    onStatusFilterChange?.('all');
    onFunctionFilterChange?.('');
  }, [onStatusFilterChange, onFunctionFilterChange]);

  const handleReplay = useCallback(
    (tx: HistoryRecordLike) => {
      const payload = buildReplayPayload(tx);
      if (!payload) return;
      saveReplayPayload(payload);
      onReplaySimulation?.(payload);
    },
    [onReplaySimulation],
  );

  const filteredTransactions = useMemo(
    () => filterTransactions(transactions, activeFilter),
    [transactions, activeFilter],
  );
  // Real-time text search across contract address and method name.
  const searchedTransactions = useMemo(() => {
    const query = searchQuery.trim().toLowerCase();
    if (!query) return filteredTransactions;
    return filteredTransactions.filter((tx) => {
      const address = (tx.contractId ?? '').toLowerCase();
      const method = (tx.functionName ?? '').toLowerCase();
      return address.includes(query) || method.includes(query);
    });
  }, [filteredTransactions, searchQuery]);

  const sortedTransactions = useMemo(() => {
    if (!sortKey) return filteredTransactions;
    const dir = sortDirection === 'asc' ? 1 : -1;
    return [...filteredTransactions].sort((a, b) => {
      if (sortKey === 'timestamp') {
        return (new Date(a.timestamp).getTime() - new Date(b.timestamp).getTime()) * dir;
      }
      if (sortKey === 'fee') {
        return (Number(a.fee ?? 0) - Number(b.fee ?? 0)) * dir;
      }
      return (STATUS_ORDER[a.status] - STATUS_ORDER[b.status]) * dir;
    });
  }, [filteredTransactions, sortKey, sortDirection]);

  const handleSort = useCallback((key: SortKey) => {
    setSortKey((prevKey) => {
      if (prevKey === key) {
        setSortDirection((prevDir) => (prevDir === 'asc' ? 'desc' : 'asc'));
        return prevKey;
      }
      setSortDirection('desc');
      return key;
    });
    setPage(1);
    setVisibleLimit(PER_PAGE);
    setTableScrollTop(0);
  }, []);

  // Jump back to the first page/batch whenever filters or page size change.
  useEffect(() => {
    setPage(1);
    setVisibleLimit(PER_PAGE);
  }, [activeFilter, pageSize]);

  const { items: pageItems, page: currentPage, totalPages, total } = useMemo(
    () => paginate(sortedTransactions, page, pageSize),
    [sortedTransactions, page, pageSize],
  );

  const hasMore = visibleLimit < sortedTransactions.length;

  const handleLoadMore = useCallback(() => {
    if (isFetchingMore || !hasMore) return;
    setIsFetchingMore(true);
    setTimeout(() => {
      setVisibleLimit((prev) => Math.min(sortedTransactions.length, prev + PER_PAGE));
      setIsFetchingMore(false);
    }, 300);
  }, [isFetchingMore, hasMore, sortedTransactions.length]);

  const sentinelRef = useInfiniteScroll({
    onLoadMore: handleLoadMore,
    hasMore: isInfiniteMode && hasMore,
    isLoading: isFetchingMore,
  });

  const visibleTransactions = useMemo(() => {
    return isInfiniteMode ? sortedTransactions.slice(0, visibleLimit) : pageItems;
  }, [isInfiniteMode, sortedTransactions, visibleLimit, pageItems]);

  const useWindowedRows = isInfiniteMode && visibleTransactions.length > VIRTUALIZE_AFTER;
  const rowWindow = useWindowedRows
    ? computeVirtualWindow({
        total: visibleTransactions.length,
        scrollTop: tableScrollTop,
        viewportHeight: VIRTUAL_VIEWPORT_HEIGHT,
        rowHeight: VIRTUAL_ROW_HEIGHT,
        overscan: VIRTUAL_OVERSCAN,
      })
    : null;
  const renderedTransactions = rowWindow
    ? visibleTransactions.slice(rowWindow.startIndex, rowWindow.endIndex)
    : visibleTransactions;

  const handleTableScroll = useCallback((event: React.UIEvent<HTMLDivElement>) => {
    setTableScrollTop(event.currentTarget.scrollTop);
  }, []);

  const handleToggleMode = useCallback(() => {
    setIsInfiniteMode((prev) => !prev);
    setTableScrollTop(0);
    if (tableScrollRef.current) tableScrollRef.current.scrollTop = 0;
  }, []);

  const explorerUrl =
    process.env.NEXT_PUBLIC_STELLAR_EXPLORER_URL ?? 'https://stellar.expert/explorer/testnet';

  const exportToCSV = useCallback(() => {
    if (!sortedTransactions.length) return;
    exportTransactionsToCsv(sortedTransactions as unknown as TransactionHistoryRow[]);
  }, [sortedTransactions]);

  const exportFilteredToCSV = useCallback(() => {
    if (!sortedTransactions.length) return;
    exportTransactionsToCsv(sortedTransactions as unknown as TransactionHistoryRow[]);
  }, [sortedTransactions]);

  const exportToJSON = useCallback(() => {
    const jsonContent = JSON.stringify(transactions, null, 2);
    const blob = new Blob([jsonContent], { type: 'application/json;charset=utf-8;' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.setAttribute('href', url);
    link.setAttribute('download', `telemetry_events_${Date.now()}.json`);
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
    URL.revokeObjectURL(url);
  }, [transactions]);

  const hasActiveFilter =
    activeFilter.status !== 'all' ||
    activeFilter.functionName.trim().length > 0 ||
    activeFilter.contract.trim().length > 0 ||
    activeFilter.dateFrom.trim().length > 0 ||
    activeFilter.dateTo.trim().length > 0 ||
    activeFilter.searchQuery.trim().length > 0;

  const filterAndSearchControls = (
    <div className="space-y-2 border-b border-[#30363d] px-4 py-3">
      {/* Search across contract, function, error text, and hash */}
      <div className="relative">
        <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[#8b949e]" />
        <input
          type="text"
          value={activeFilter.searchQuery}
          onChange={(e) => updateSessionFilter('searchQuery', e.target.value)}
          placeholder="Search by contract, function, error text, or hash..."
          aria-label="Search by contract, function, error text, or hash"
          className="w-full rounded border border-[#30363d] bg-[#161b22] py-1.5 pl-8 pr-2 text-xs text-[#c9d1d9] placeholder:text-[#6e7681] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
        />
      </div>

      {/* Structured filters: status, contract, function, date range */}
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-6">
        <select
          value={activeFilter.status}
          onChange={(e) => handleStatusChange(e.target.value as TransactionStatus | 'all')}
          aria-label="Filter by status"
          className="rounded border border-[#30363d] bg-[#161b22] px-2 py-1.5 text-xs text-[#c9d1d9] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
        >
          <option value="all">All statuses</option>
          <option value="success">Success</option>
          <option value="failed">Failed</option>
          <option value="pending">Pending</option>
        </select>

        <input
          type="text"
          value={activeFilter.contract}
          onChange={(e) => updateSessionFilter('contract', e.target.value)}
          placeholder="Contract ID..."
          aria-label="Filter by contract"
          className="rounded border border-[#30363d] bg-[#161b22] px-2.5 py-1.5 text-xs text-[#c9d1d9] placeholder:text-[#6e7681] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
        />

        <input
          type="text"
          value={activeFilter.functionName}
          onChange={(e) => handleFunctionChange(e.target.value)}
          placeholder="Function name..."
          aria-label="Filter by function name"
          className="rounded border border-[#30363d] bg-[#161b22] px-2.5 py-1.5 text-xs text-[#c9d1d9] placeholder:text-[#6e7681] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
        />

        <input
          type="date"
          value={activeFilter.dateFrom}
          onChange={(e) => updateSessionFilter('dateFrom', e.target.value)}
          aria-label="Filter from date"
          title="From date"
          className="rounded border border-[#30363d] bg-[#161b22] px-2 py-1.5 text-xs text-[#c9d1d9] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
        />

        <input
          type="date"
          value={activeFilter.dateTo}
          onChange={(e) => updateSessionFilter('dateTo', e.target.value)}
          aria-label="Filter to date"
          title="To date"
          className="rounded border border-[#30363d] bg-[#161b22] px-2 py-1.5 text-xs text-[#c9d1d9] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
        />

        <button
          type="button"
          onClick={handleClearFilters}
          disabled={!hasActiveFilter}
          className={clsx(
            'inline-flex items-center justify-center gap-1 rounded border border-[#30363d] bg-[#161b22] px-2.5 py-1.5 text-xs text-[#8b949e] transition-colors',
            hasActiveFilter
              ? 'hover:border-[#8b949e] hover:text-[#c9d1d9]'
              : 'cursor-not-allowed opacity-40',
          )}
        >
          <X className="h-3 w-3" /> Clear
        </button>
      </div>
    </div>
  );

  const visiblePages = useMemo(
    () => getVisiblePageNumbers(currentPage, totalPages),
    [currentPage, totalPages],
  );

  const paginationControls = !isInfiniteMode && totalPages > 1 && (
    <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[#30363d] px-4 py-3">
      <div className="flex items-center gap-2 text-xs text-[#8b949e]">
        <span>Rows per page</span>
        <select
          value={pageSize}
          onChange={(e) => setPageSize(Number(e.target.value))}
          aria-label="Rows per page"
          className="rounded border border-[#30363d] bg-[#161b22] px-2 py-1 text-xs text-[#c9d1d9] focus:outline-none focus:ring-1 focus:ring-cyan-500/50"
        >
          {PAGE_SIZE_OPTIONS.map((size) => (
            <option key={size} value={size}>
              {size}
            </option>
          ))}
        </select>
      </div>
      <div className="flex items-center gap-1.5">
        <PaginationButton disabled={currentPage <= 1} onClick={() => setPage(currentPage - 1)}>
          Prev
        </PaginationButton>
        {visiblePages.map((p, idx) =>
          p === 'ellipsis' ? (
            <span key={`ellipsis-${idx}`} className="px-1 text-xs text-[#8b949e]">
              …
            </span>
          ) : (
            <PaginationButton key={p} active={p === currentPage} onClick={() => setPage(p)}>
              {p}
            </PaginationButton>
          ),
        )}
        <PaginationButton
          disabled={currentPage >= totalPages}
          onClick={() => setPage(currentPage + 1)}
        >
          Next
        </PaginationButton>
      </div>
    </div>
  );

  if (!loading && transactions.length === 0) {
    return (
      <div className="rounded-lg border border-[#30363d] bg-[#0d1117] p-8 text-center text-sm text-[#8b949e]">
        No transactions yet.
      </div>
    );
  }

  return (
    <div className="overflow-hidden rounded-lg border border-[#30363d] bg-[#0d1117]">
      <div className="flex items-center justify-end gap-2 border-b border-[#30363d] px-4 py-2">
        <button
          type="button"
          onClick={exportFilteredToCSV}
          className="inline-flex items-center gap-1 rounded border border-[#30363d] bg-[#161b22] px-2.5 py-1.5 text-xs text-[#8b949e] hover:border-[#8b949e] hover:text-[#c9d1d9]"
        >
          <Download className="h-3 w-3" /> Export Filtered CSV
        </button>
        <button
          type="button"
          onClick={exportToCSV}
          className="inline-flex items-center gap-1 rounded border border-[#30363d] bg-[#161b22] px-2.5 py-1.5 text-xs text-[#8b949e] hover:border-[#8b949e] hover:text-[#c9d1d9]"
        >
          <Download className="h-3 w-3" /> Export CSV
        </button>
      </div>
      {filterAndSearchControls}
      <div
        ref={tableScrollRef}
        className={clsx('overflow-x-auto', useWindowedRows && 'overflow-y-auto')}
        style={useWindowedRows ? { maxHeight: VIRTUAL_VIEWPORT_HEIGHT } : undefined}
        onScroll={useWindowedRows ? handleTableScroll : undefined}
      >
        <table className="w-full border-collapse text-sm">
          <thead className="border-b border-[#30363d] bg-[#161b22]">
            <tr>
              <th scope="col" className="px-4 py-3 text-left text-xs font-semibold uppercase tracking-wide text-[#8b949e]">
                Transaction
              </th>
              <th scope="col" className="px-4 py-3 text-left text-xs font-semibold uppercase tracking-wide text-[#8b949e]">
                Method
              </th>
              <SortableHeader
                label="Status"
                sortKey="status"
                activeKey={sortKey}
                direction={sortDirection}
                onSort={handleSort}
              />
              <SortableHeader
                label="Timestamp"
                sortKey="timestamp"
                activeKey={sortKey}
                direction={sortDirection}
                onSort={handleSort}
              />
              <SortableHeader
                label="Gas Cost"
                sortKey="fee"
                activeKey={sortKey}
                direction={sortDirection}
                onSort={handleSort}
              />
              <th scope="col" className="px-4 py-3 text-left text-xs font-semibold uppercase tracking-wide text-[#8b949e]">
                Actions
              </th>
            </tr>
          </thead>
          <tbody>
            {loading
              ? Array.from({ length: 5 }).map((_, i) => <SkeletonRow key={i} />)
              : (() => {
                  const rows = renderedTransactions.map((tx) => (
                  <tr key={tx.hash} className="border-b border-[#21262d] last:border-0 hover:bg-[#161b22]">
                    <td className="px-4 py-3 font-mono text-xs text-[#c9d1d9]">
                      <div className="flex items-center gap-2">
                        <span className="truncate">{tx.hash}</span>
                        <CopyButton text={tx.hash} />
                      </div>
                      {tx.error && (
                        <div className="mt-1 truncate text-[11px] text-red-400" title={tx.error}>
                          {tx.error}
                        </div>
                      )}
                    </td>
                    <td className="px-4 py-3 text-xs text-[#c9d1d9]">{tx.functionName}</td>
                    <td className="px-4 py-3">{statusBadge(tx.status)}</td>
                    <td className="px-4 py-3 text-xs text-[#8b949e]">
                      {new Date(tx.timestamp).toLocaleString()}
                    </td>
                    <td className="px-4 py-3 text-xs text-[#8b949e]">
                      {tx.fee ? `${tx.fee} XLM` : '—'}
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        <button
                          type="button"
                          onClick={() => handleReplay(tx)}
                          title="Replay simulation with saved parameters"
                          aria-label={`Replay simulation for ${tx.functionName}`}
                          className="inline-flex items-center gap-1 rounded border border-[#30363d] bg-[#161b22] px-2 py-1 text-xs text-cyan-400 hover:border-cyan-500/60 hover:text-cyan-300 transition-colors"
                        >
                          <RotateCcw className="h-3 w-3" /> Replay
                        </button>
                        <a
                          href={`${explorerUrl}/tx/${tx.hash}`}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="inline-flex items-center gap-1 text-xs text-cyan-400 hover:text-cyan-300"
                        >
                          View <ExternalLink className="h-3 w-3" />
                        </a>
                      </div>
                    </td>
                  </tr>
                  ));
                  if (!rowWindow) return rows;
                  return (
                    <>
                      {rowWindow.paddingTop > 0 && (
                        <tr aria-hidden="true">
                          <td colSpan={6} style={{ height: rowWindow.paddingTop, padding: 0, border: 0 }} />
                        </tr>
                      )}
                      {rows}
                      {rowWindow.paddingBottom > 0 && (
                        <tr aria-hidden="true">
                          <td colSpan={6} style={{ height: rowWindow.paddingBottom, padding: 0, border: 0 }} />
                        </tr>
                      )}
                    </>
                  );
                })()}
          </tbody>
        </table>
      </div>
      {!loading && visibleTransactions.length === 0 && (
        <div className="px-4 py-8 text-center text-sm text-[#8b949e]">
          No transactions match your filters.
        </div>
      )}
      {paginationControls}
      {isInfiniteMode && hasMore && (
        <div ref={sentinelRef} className="flex items-center justify-center gap-2 py-4 text-xs text-[#8b949e]">
          {isFetchingMore ? (
            <>
              <Loader2 className="h-4 w-4 animate-spin" /> Loading more...
            </>
          ) : (
            'Scroll for more'
          )}
        </div>
      )}
      <div className="flex items-center justify-between border-t border-[#30363d] px-4 py-3">
        <span className="text-xs text-[#8b949e]">
          {total} transaction{total === 1 ? '' : 's'}
          {hasActiveFilter ? ' (filtered)' : ''}
        </span>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={handleToggleMode}
            className="rounded border border-[#30363d] bg-[#161b22] px-2.5 py-1.5 text-xs text-[#8b949e] hover:border-[#8b949e] hover:text-[#c9d1d9]"
          >
            {isInfiniteMode ? 'Paginate' : 'Infinite scroll'}
          </button>
          <button
            type="button"
            onClick={exportToJSON}
            className="inline-flex items-center gap-1 rounded border border-[#30363d] bg-[#161b22] px-2.5 py-1.5 text-xs text-[#8b949e] hover:border-[#8b949e] hover:text-[#c9d1d9]"
          >
            <Download className="h-3 w-3" /> JSON
          </button>
        </div>
      </div>
    </div>
  );
}

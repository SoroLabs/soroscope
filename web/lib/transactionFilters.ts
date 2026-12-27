import type { TransactionRecord, TransactionStatus } from './sorobantypes';
import { filterHistoryRecords, type HistoryRecordLike } from './historyStorage';

export interface TransactionFilter {
  status: TransactionStatus | 'all';
  functionName: string;
  contract?: string;
  dateFrom?: string;
  dateTo?: string;
  searchQuery?: string;
}

export const DEFAULT_TRANSACTION_FILTER: TransactionFilter = {
  status: 'all',
  functionName: '',
  contract: '',
  dateFrom: '',
  dateTo: '',
  searchQuery: '',
};

export function filterTransactions<T extends TransactionRecord & Partial<HistoryRecordLike>>(
  transactions: T[],
  filter: TransactionFilter,
): T[] {
  return filterHistoryRecords(transactions, filter);
}

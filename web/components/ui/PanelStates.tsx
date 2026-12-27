'use client';

/**
 * Shared loading, empty and error states for dashboard panels (#1586).
 *
 * Each state reserves the same minimum height as the panel it stands in for,
 * so switching between them does not shift the layout. Colors use the dark
 * slate palette with light-mode fallbacks.
 */

import React from 'react';
import { AlertTriangle, Inbox } from 'lucide-react';
import type { PanelEmptyAction } from '../../lib/panelState';

interface PanelFrameProps {
  minHeight: number;
  className?: string;
  children: React.ReactNode;
}

function PanelFrame({ minHeight, className = '', children }: PanelFrameProps) {
  return (
    <div
      className={`flex w-full flex-col items-center justify-center rounded-xl border border-slate-200 bg-slate-50 p-6 text-center dark:border-slate-800 dark:bg-slate-900/60 ${className}`}
      style={{ minHeight }}
    >
      {children}
    </div>
  );
}

export interface PanelSkeletonProps {
  /** Announced to screen readers while loading. */
  label: string;
  minHeight: number;
  lines?: number;
}

/** Pulsing placeholder with a fixed height; announced as busy. */
export function PanelSkeleton({ label, minHeight, lines = 4 }: PanelSkeletonProps) {
  return (
    <div
      role="status"
      aria-busy="true"
      aria-live="polite"
      data-testid="panel-skeleton"
      className="w-full animate-pulse rounded-xl border border-slate-200 bg-slate-50 p-5 dark:border-slate-800 dark:bg-slate-900/60"
      style={{ minHeight }}
    >
      <span className="sr-only">{label}</span>
      <div className="mb-4 h-4 w-1/3 rounded bg-slate-200 dark:bg-slate-800" />
      {Array.from({ length: lines }, (_, i) => (
        <div
          key={i}
          className="mb-3 h-3 rounded bg-slate-200 dark:bg-slate-800"
          style={{ width: `${90 - i * 12}%` }}
        />
      ))}
    </div>
  );
}

export interface PanelEmptyStateProps {
  title: string;
  description: string;
  minHeight: number;
  actions?: readonly PanelEmptyAction[];
  onAction?: (actionId: string) => void;
}

/** Explains why the panel is empty and offers the workflow that fills it. */
export function PanelEmptyState({ title, description, minHeight, actions = [], onAction }: PanelEmptyStateProps) {
  return (
    <PanelFrame minHeight={minHeight}>
      <div data-testid="panel-empty-state" className="flex flex-col items-center">
        <Inbox className="mb-3 h-8 w-8 text-slate-400 dark:text-slate-500" aria-hidden="true" />
        <p className="text-sm font-semibold text-slate-800 dark:text-slate-200">{title}</p>
        <p className="mt-1 max-w-sm text-xs leading-relaxed text-slate-500 dark:text-slate-400">{description}</p>
        {actions.length > 0 && onAction && (
          <div className="mt-4 flex flex-wrap justify-center gap-2">
            {actions.map((action, index) => (
              <button
                key={action.id}
                type="button"
                onClick={() => onAction(action.id)}
                className={
                  index === 0
                    ? 'rounded-md bg-cyan-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-cyan-500'
                    : 'rounded-md border border-slate-300 px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-200 dark:hover:bg-slate-800'
                }
              >
                {action.label}
              </button>
            ))}
          </div>
        )}
      </div>
    </PanelFrame>
  );
}

export interface PanelErrorStateProps {
  title?: string;
  message: string;
  minHeight: number;
  onRetry?: () => void;
}

/** Shows what failed, with an optional retry. */
export function PanelErrorState({ title = 'Could not load this panel', message, minHeight, onRetry }: PanelErrorStateProps) {
  return (
    <PanelFrame minHeight={minHeight} className="border-red-200 bg-red-50 dark:border-red-900/60 dark:bg-red-950/30">
      <div role="alert" data-testid="panel-error-state" className="flex flex-col items-center">
        <AlertTriangle className="mb-3 h-8 w-8 text-red-500 dark:text-red-400" aria-hidden="true" />
        <p className="text-sm font-semibold text-red-800 dark:text-red-200">{title}</p>
        <p className="mt-1 max-w-sm text-xs leading-relaxed text-red-700 dark:text-red-200/80">{message}</p>
        {onRetry && (
          <button
            type="button"
            onClick={onRetry}
            className="mt-4 rounded-md border border-red-300 px-3 py-1.5 text-xs font-medium text-red-800 hover:bg-red-100 dark:border-red-700/70 dark:text-red-100 dark:hover:bg-red-900/40"
          >
            Try again
          </button>
        )}
      </div>
    </PanelFrame>
  );
}

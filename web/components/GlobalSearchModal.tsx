'use client';

import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useRouter } from 'next/router';
import { useTheme } from 'next-themes';
import { CornerDownLeft, Search, X } from 'lucide-react';

import {
  buildCommandRegistry,
  filterCommands,
  isDismissShortcut,
  isSearchShortcut,
  moveHighlight,
} from '../lib/searchCommands';
import type { SearchCommand } from '../lib/searchCommands';
import {
  availableActions,
  buildPaletteResults,
  dispatchCommand,
  loadRecentCommandIds,
  recordRecentCommand,
} from '../lib/commandActions';
import { MOCK_CONTRACT_FUNCTIONS } from '../lib/sorobantypes';
import { useOptionalNetwork, type NetworkId } from '../context/NetworkContext';

/**
 * Custom event fired when a non-navigation command is picked, so pages can
 * react without the modal needing to know about their internal state.
 */
export const SEARCH_COMMAND_EVENT = 'soroscope:search-command';

/** Every tabbable element inside the dialog, in DOM order (skips tabIndex={-1} options). */
const FOCUSABLE_SELECTOR =
  'button:not([disabled]):not([tabindex="-1"]), input:not([disabled]), a[href], [tabindex]:not([tabindex="-1"])';
function browserStorage(): Storage | null {
  try {
    return typeof window !== 'undefined' ? window.localStorage : null;
  } catch {
    return null;
  }
}

/**
 * App-wide command palette: navigation, contract functions and actions
 * (#1587).
 *
 * Mounted once in `_app`, so Cmd+K / Ctrl+K works on every page without moving
 * the mouse to the header.
 *
 * Accessibility (issue #1571):
 * - Cmd/Ctrl+K toggles the modal and moves focus into the search input.
 * - ArrowUp/Down move the active option, Enter runs it, Escape closes.
 * - Tab is trapped inside the dialog so keyboard focus never escapes behind it.
 * - Focus is restored to the previously focused element on close.
 * - ARIA: `dialog` + `combobox`/`listbox`/`option` roles with
 *   `aria-activedescendant` linking the input to the highlighted option.
 * the mouse to the header. With an empty query, recently used commands are
 * listed first; they persist across reloads.
 */
export function GlobalSearchModal() {
  const router = useRouter();
  const network = useOptionalNetwork();
  const { resolvedTheme, setTheme } = useTheme();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [highlight, setHighlight] = useState(0);
  const [recentIds, setRecentIds] = useState<string[]>([]);
  const inputRef = useRef<HTMLInputElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  /** Element that had focus before the modal opened; restored on close. */
  const previousFocusRef = useRef<HTMLElement | null>(null);

  const commands = useMemo(
    () =>
      buildCommandRegistry({
        functions: MOCK_CONTRACT_FUNCTIONS,
        extra: availableActions(router?.pathname),
      }),
    [router?.pathname],
  );
  const results = useMemo(
    () => (query.trim() === '' ? buildPaletteResults(commands, query, recentIds) : filterCommands(commands, query)),
    [commands, query, recentIds],
  );

  // Load the persisted recent commands each time the palette opens.
  useEffect(() => {
    if (open) setRecentIds(loadRecentCommandIds(browserStorage()));
  }, [open]);

  const close = useCallback(() => {
    setOpen(false);
    setQuery('');
    setHighlight(0);

    // Restore focus to the trigger element so keyboard users are not dropped
    // back at the top of the document (no focus loss on close).
    const previous = previousFocusRef.current;
    previousFocusRef.current = null;
    if (previous && document.contains(previous)) {
      window.setTimeout(() => previous.focus(), 0);
    }
  }, []);

  const openModal = useCallback(() => {
    previousFocusRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setOpen(true);
  }, []);

  const runCommand = useCallback(
    (command: SearchCommand | undefined) => {
      if (!command) return;
      close();
      setRecentIds(recordRecentCommand(browserStorage(), command.id));

      dispatchCommand(command, {
        navigate: (href) => void router.push(href),
        switchNetwork: network ? (id) => network.setNetworkId(id as NetworkId) : undefined,
        toggleTheme: () => setTheme(resolvedTheme === 'dark' ? 'light' : 'dark'),
        // Page-level actions (select a function, upload WASM, re-run the last
        // simulation) are handled by the page that owns that state.
        emit: (action, payload) => {
          if (typeof window === 'undefined') return;
          window.dispatchEvent(new CustomEvent(SEARCH_COMMAND_EVENT, { detail: { action, payload } }));
        },
      });
    },
    [close, network, resolvedTheme, router, setTheme],
  );

  // Global shortcut listener — intentionally on window so it fires regardless
  // of which element currently has focus.
  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      // Handle search shortcut (Cmd+K or Ctrl+K)
      if (isSearchShortcut(event)) {
        event.preventDefault();
        if (open) {
          close();
        } else {
          openModal();
        }
        return;
      }

      // Handle dismiss shortcut (Escape) — only if modal is open
      if (isDismissShortcut(event) && open) {
        event.preventDefault();
        close();
      }
    };

    window.addEventListener('keydown', handleKeyDown);

    // Cleanup: Remove listener when component unmounts or dependencies change
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [open, close, openModal]);

  // Focus the input and lock background scroll while the overlay is up.
  useEffect(() => {
    if (!open) {
      document.body.style.overflow = '';
      return;
    }

    document.body.style.overflow = 'hidden';
    const timer = window.setTimeout(() => inputRef.current?.focus(), 0);
    return () => {
      window.clearTimeout(timer);
      document.body.style.overflow = '';
    };
  }, [open]);

  useEffect(() => {
    setHighlight(0);
  }, [results]);

  if (!open) return null;

  const activeOptionId =
    results.length > 0
      ? `global-search-option-${results[Math.min(highlight, results.length - 1)].id}`
      : undefined;

  const handleInputKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      setHighlight((current) => moveHighlight(current, 1, results.length));
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      setHighlight((current) => moveHighlight(current, -1, results.length));
    } else if (event.key === 'Enter') {
      event.preventDefault();
      runCommand(results[Math.min(highlight, Math.max(results.length - 1, 0))]);
    }
  };

  // Tab / Shift+Tab cycle within the dialog instead of escaping to the page
  // behind the modal (focus trap). Options use tabIndex={-1} (combobox
  // pattern), so the tab stops are the input and the close button.
  const handlePanelKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;

    const focusables = panelRef.current
      ? Array.from(panelRef.current.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR))
      : [];
    if (focusables.length < 2) return;

    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    const active = document.activeElement;

    if (event.shiftKey && active === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && active === last) {
      event.preventDefault();
      first.focus();
    }
  };

  return (
    <div
      className="fixed inset-0 z-[100] flex items-start justify-center px-4 pt-[12vh]"
      role="dialog"
      aria-modal="true"
      aria-label="Global search"
    >
      <div
        className="fixed inset-0 bg-slate-950/80 backdrop-blur-sm"
        onClick={close}
        aria-hidden="true"
      />

      <div
        ref={panelRef}
        onKeyDown={handlePanelKeyDown}
        className="relative z-10 w-full max-w-xl overflow-hidden rounded-2xl border border-slate-700 bg-slate-900 shadow-2xl"
      >
        <div className="flex items-center gap-3 border-b border-slate-800 px-4 py-3">
          <Search className="h-4 w-4 shrink-0 text-slate-500" aria-hidden="true" />
          <input
            ref={inputRef}
            type="text"
            role="combobox"
            aria-expanded="true"
            aria-controls="global-search-results"
            aria-autocomplete="list"
            aria-activedescendant={activeOptionId}
            aria-label="Search pages, functions and settings"
            placeholder="Search pages, functions and settings..."
            aria-label="Search commands"
            aria-activedescendant={results[highlight] ? `global-search-option-${results[highlight].id}` : undefined}
            placeholder="Search pages, functions and actions..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleInputKeyDown}
            className="w-full bg-transparent text-sm text-slate-100 placeholder:text-slate-500 focus:outline-none"
          />
          <button
            type="button"
            onClick={close}
            aria-label="Close search"
            className="shrink-0 rounded p-1 text-slate-500 transition-colors hover:text-slate-200"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <ul id="global-search-results" role="listbox" aria-label="Search results" className="max-h-80 overflow-y-auto py-2">
          {results.length === 0 && (
            <li className="px-4 py-6 text-center text-sm text-slate-500">
              No matches for &ldquo;{query}&rdquo;
            </li>
          )}

          {results.map((command, index) => (
            <li
              key={command.id}
              key={`${command.group}-${command.id}`}
              id={`global-search-option-${command.id}`}
              role="option"
              aria-selected={index === highlight}
            >
              <button
                type="button"
                tabIndex={-1}
                onMouseEnter={() => setHighlight(index)}
                onClick={() => runCommand(command)}
                className={`flex w-full items-center justify-between gap-3 px-4 py-2.5 text-left transition-colors ${
                  index === highlight ? 'bg-cyan-500/10' : 'hover:bg-slate-800/60'
                }`}
              >
                <span className="min-w-0">
                  <span
                    className={`block truncate text-sm font-medium ${
                      index === highlight ? 'text-cyan-300' : 'text-slate-200'
                    }`}
                  >
                    {command.title}
                  </span>
                  {command.subtitle && (
                    <span className="block truncate text-xs text-slate-500">
                      {command.subtitle}
                    </span>
                  )}
                </span>
                <span className="shrink-0 text-[10px] uppercase tracking-wide text-slate-500">
                  {command.group}
                </span>
              </button>
            </li>
          ))}
        </ul>

        <div className="flex items-center justify-between border-t border-slate-800 px-4 py-2 text-[11px] text-slate-500">
          <span className="flex items-center gap-1.5">
            <CornerDownLeft className="h-3 w-3" /> to select &bull; ↑↓ to navigate
          </span>
          <span>esc to close</span>
        </div>
      </div>
    </div>
  );
}

export default GlobalSearchModal;

"use client";

import React, { useState, useEffect, useCallback, useRef } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { RefreshCw, Wifi, WifiOff, X } from "lucide-react";
import { offlineRequestQueue, type OfflineQueueStatus } from "../lib/requestQueue";

type OfflineState = "online" | "offline" | "reconnecting";

/**
 * OfflineBanner - A dismissible top-of-page banner that monitors network connectivity.
 *
 * - Shows a warning banner when the browser detects the device is offline.
 * - Shows a "Back online! Reconnecting..." success banner briefly when connectivity returns.
 * - Can be dismissed manually via the close button (persists for the current session until
 *   the offline state is re-triggered).
 * - Shows the offline request queue (#1576): how many requests are queued, when
 *   the last retry ran, and a manual Retry button. Stays visible while requests
 *   are queued, even once back online.
 */
function formatTime(ts: number | null): string {
  if (!ts) return "never";
  return new Date(ts).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

export function OfflineBanner() {
  const [offlineState, setOfflineState] = useState<OfflineState>(
    typeof navigator !== "undefined" && !navigator.onLine ? "offline" : "online"
  );
  const [dismissed, setDismissed] = useState(false);
  const [queue, setQueue] = useState<OfflineQueueStatus>(() => offlineRequestQueue.getStatus());
  const reconnectTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const mountedRef = useRef(true);

  // Track the offline queue and flush it automatically on reconnect.
  useEffect(() => {
    const unsubscribe = offlineRequestQueue.subscribe(setQueue);
    const detach = offlineRequestQueue.attach(window);
    return () => {
      unsubscribe();
      detach();
    };
  }, []);

  // Cleanup on unmount
  useEffect(() => {
    return () => {
      mountedRef.current = false;
      if (reconnectTimerRef.current) {
        clearTimeout(reconnectTimerRef.current);
      }
    };
  }, []);

  const handleOnline = useCallback(() => {
    if (!mountedRef.current) return;
    // If we were offline, show the "back online" banner briefly
    if (offlineState === "offline") {
      setOfflineState("reconnecting");
      setDismissed(false);

      // Auto-dismiss after 3 seconds
      if (reconnectTimerRef.current) {
        clearTimeout(reconnectTimerRef.current);
      }
      reconnectTimerRef.current = setTimeout(() => {
        if (mountedRef.current) {
          setOfflineState("online");
          setDismissed(false);
        }
      }, 3000);
    }
  }, [offlineState]);

  const handleOffline = useCallback(() => {
    if (!mountedRef.current) return;
    setOfflineState("offline");
    setDismissed(false);

    // Clear any pending reconnect timer
    if (reconnectTimerRef.current) {
      clearTimeout(reconnectTimerRef.current);
      reconnectTimerRef.current = null;
    }
  }, []);

  useEffect(() => {
    window.addEventListener("online", handleOnline);
    window.addEventListener("offline", handleOffline);

    return () => {
      window.removeEventListener("online", handleOnline);
      window.removeEventListener("offline", handleOffline);
    };
  }, [handleOnline, handleOffline]);

  const hasQueue = queue.count > 0;

  // If online with nothing queued, or dismissed, don't show anything
  if ((offlineState === "online" && !hasQueue) || dismissed) {
    return null;
  }

  const isOffline = offlineState === "offline";
  const queueSummary = hasQueue
    ? `${queue.count} request${queue.count === 1 ? "" : "s"} queued · last retry ${formatTime(queue.lastRetryAt)}${
        queue.lastError ? ` · ${queue.lastError}` : ""
      }`
    : null;

  return (
    <AnimatePresence mode="wait">
      <motion.div
        key={isOffline ? "offline" : "online"}
        initial={{ height: 0, opacity: 0, y: -20 }}
        animate={{ height: "auto", opacity: 1, y: 0 }}
        exit={{ height: 0, opacity: 0, y: -20 }}
        transition={{ duration: 0.3, ease: "easeInOut" }}
        className="overflow-hidden"
      >
        <div
          role="status"
          aria-live="polite"
          className={`relative flex items-center justify-between gap-3 px-4 py-3 sm:px-6 lg:px-8 ${
            isOffline
              ? "bg-red-950/80 border-b border-red-800/50"
              : "bg-emerald-950/80 border-b border-emerald-800/50"
          }`}
        >
          <div className="flex items-center gap-3 text-sm font-medium">
            {isOffline ? (
              <>
                <span className="flex h-7 w-7 items-center justify-center rounded-full bg-red-900/60 ring-1 ring-red-700/50">
                  <WifiOff className="h-4 w-4 text-red-400" />
                </span>
                <span className="text-red-300">
                  You are offline. Check your connection.
                  {hasQueue && " Actions will be sent when you reconnect."}
                </span>
              </>
            ) : (
              <>
                <span className="flex h-7 w-7 items-center justify-center rounded-full bg-emerald-900/60 ring-1 ring-emerald-700/50">
                  <Wifi className="h-4 w-4 text-emerald-400" />
                </span>
                <span className="text-emerald-300">
                  {queue.flushing ? "Back online! Sending queued requests..." : hasQueue ? "Back online." : "Back online! Reconnecting..."}
                </span>
              </>
            )}
            {queueSummary && (
              <span className={`text-xs ${isOffline ? "text-red-200/80" : "text-emerald-200/80"}`} data-testid="offline-queue-status">
                {queueSummary}
              </span>
            )}
          </div>

          {hasQueue && (
            <button
              type="button"
              onClick={() => {
                void offlineRequestQueue.retryNow();
              }}
              disabled={isOffline || queue.flushing}
              className="ml-auto inline-flex items-center gap-1.5 rounded-md border border-current/30 px-2.5 py-1 text-xs font-medium text-slate-100 transition-colors hover:bg-white/10 disabled:cursor-not-allowed disabled:opacity-50"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${queue.flushing ? "animate-spin" : ""}`} />
              Retry now
            </button>
          )}

          <button
            type="button"
            onClick={() => setDismissed(true)}
            aria-label="Dismiss notification"
            className={`flex h-7 w-7 items-center justify-center rounded-full transition-colors ${
              isOffline
                ? "text-red-400 hover:bg-red-800/60 hover:text-red-300"
                : "text-emerald-400 hover:bg-emerald-800/60 hover:text-emerald-300"
            }`}
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </motion.div>
    </AnimatePresence>
  );
}


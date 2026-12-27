import type { AppProps } from "next/app";
import { Inter, JetBrains_Mono } from "next/font/google";
import "../styles/globals.css";
import { ThemeProvider } from "next-themes";
import { NetworkProvider } from "../context/NetworkContext";
import { TelemetryProvider } from "../context/TelemetryContext";
import { WalletProvider } from "../context/WalletContext";
import { ErrorBoundary } from "../components/ErrorBoundary";
import { DiagnosticsFooter } from "../components/DiagnosticsFooter";
import { GlobalSearchModal } from "../components/GlobalSearchModal";
import { KeyboardShortcutsModal } from "../components/KeyboardShortcutsModal";
import { OfflineBanner } from "../components/OfflineBanner";
import { ToastHost } from "../components/Toast";
import { useEffect, useState } from "react";
import { useRouter } from "next/router";
import { DebugPanel } from "../components/DebugPanel";
import { initObservability } from "../lib/observability";

const inter = Inter({
  subsets: ["latin"],
  display: "swap",
  variable: "--font-inter",
});

const jetBrainsMono = JetBrains_Mono({
  subsets: ["latin"],
  display: "swap",
  variable: "--font-jetbrains-mono",
});

/**
 * Thin top-of-page progress bar shown while a Next.js route transition is in
 * flight (issue #1569). Announced via `role="status"` for screen readers so
 * navigation is never silent for assistive-tech users.
 */
function RouteLoadingBar() {
  const router = useRouter();
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    const start = () => setLoading(true);
    const done = () => setLoading(false);

    router.events.on("routeChangeStart", start);
    router.events.on("routeChangeComplete", done);
    router.events.on("routeChangeError", done);

    return () => {
      router.events.off("routeChangeStart", start);
      router.events.off("routeChangeComplete", done);
      router.events.off("routeChangeError", done);
    };
  }, [router]);

  if (!loading) return null;

  return (
    <div
      role="status"
      aria-label="Loading page"
      className="fixed inset-x-0 top-0 z-[300] h-0.5 overflow-hidden bg-slate-800/60"
    >
      <div className="h-full w-1/3 animate-pulse bg-cyan-500" />
    </div>
  );
}

export default function App({ Component, pageProps }: AppProps) {
  const router = useRouter();

  // Register the service worker for offline support (issue #1300).
  useEffect(() => {
    if (
      typeof window !== "undefined" &&
      "serviceWorker" in navigator &&
      process.env.NODE_ENV === "production"
    ) {
      navigator.serviceWorker
        .register("/sw.js")
        .catch((error) => {
          console.warn("Service worker registration failed:", error);
        });
    }
  }, []);

  // Opt-in web vitals + client error reporting (issue #1602).
  useEffect(() => {
    return initObservability({ env: process.env as Record<string, string | undefined> });
  }, []);

  return (
    <div className={`${inter.variable} ${jetBrainsMono.variable} font-sans`}>
      {/* App-wide boundary: catches anything outside the routed page. */}
      <ErrorBoundary>
        <ThemeProvider attribute="class" defaultTheme="dark" enableSystem>
          <TelemetryProvider>
            <NetworkProvider>
              <WalletProvider>
                <OfflineBanner />
                <RouteLoadingBar />
                {/* Route-level boundary: keyed by path so a failed route shows
                    an actionable fallback (with reset/retry) instead of a blank
                    screen, and navigating away clears the error state. */}
                <ErrorBoundary
                  key={router.asPath}
                  title="This page ran into an error"
                  description="The route failed to render. You can retry it or navigate away — the rest of the app is unaffected."
                >
                  <Component {...pageProps} />
                </ErrorBoundary>
                {/* Mounted app-wide so Cmd+K / Ctrl+K works on every page. */}
                <GlobalSearchModal />
                {/* Mounted app-wide so ? opens the shortcuts cheat sheet on every page. */}
                <KeyboardShortcutsModal />
                <DiagnosticsFooter />
                <ToastHost />
                {/* Opt-in debug panel (?debug=1 or Ctrl+Shift+D); off when NEXT_PUBLIC_DEBUG_PANEL=off. */}
                <DebugPanel />
              </WalletProvider>
            </NetworkProvider>
          </TelemetryProvider>
        </ThemeProvider>
      </ErrorBoundary>
    </div>
  );
}

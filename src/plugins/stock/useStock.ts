import { useCallback, useEffect, useRef, useState } from "react";
import type { HostContext } from "../../host/types";
import { normalizeQuotes, type StockQuote } from "./model";
import { onStockBoot, peekStockBoot } from "./boot";
import { loadStockCodesForQuotes } from "./codes";

const POLL_MS = 15_000;

export function useStockQuotes(ctx: HostContext) {
  const [quotes, setQuotes] = useState<StockQuote[]>(
    () => peekStockBoot() ?? [],
  );
  const [error, setError] = useState("");
  const [updatedAt, setUpdatedAt] = useState<number | null>(null);
  const busy = useRef(false);

  const refresh = useCallback(async () => {
    if (busy.current) return;
    busy.current = true;
    try {
      const codes = await loadStockCodesForQuotes();
      const raw = await ctx.invoke("stock_quotes", { codes });
      setQuotes(normalizeQuotes(raw));
      setError("");
      setUpdatedAt(Date.now());
    } catch (e) {
      setError(String(e));
    } finally {
      busy.current = false;
    }
  }, [ctx]);

  useEffect(() => {
    const unsub = onStockBoot(() => {
      const boot = peekStockBoot();
      if (boot?.length) setQuotes((prev) => (prev.length ? prev : boot));
    });
    const boot = peekStockBoot();
    if (boot?.length) setQuotes((prev) => (prev.length ? prev : boot));

    const bootTimer = window.setTimeout(() => void refresh(), 1200);
    const iv = window.setInterval(() => void refresh(), POLL_MS);
    const unsubSettings = ctx.on("settings:changed", (ev) => {
      const id = (ev.detail as { pluginId?: string } | undefined)?.pluginId;
      if (id === "stock") void refresh();
    });
    return () => {
      unsub();
      unsubSettings();
      window.clearTimeout(bootTimer);
      window.clearInterval(iv);
    };
  }, [ctx, refresh]);

  return { quotes, error, updatedAt, refresh };
}

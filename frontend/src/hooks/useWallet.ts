import { useState, useCallback, useEffect } from "react";

const ACCOUNTS_KEY = "stella_accounts";
const ACTIVE_KEY = "stella_active_account";

export interface WalletAccount {
  publicKey: string;
  /** Net P&L in XLM — positive=green, negative=red, null=grey (unknown) */
  pnl: number | null;
}

function loadAccounts(): WalletAccount[] {
  try {
    return JSON.parse(localStorage.getItem(ACCOUNTS_KEY) || "[]");
  } catch {
    return [];
  }
}

function saveAccounts(accounts: WalletAccount[]) {
  localStorage.setItem(ACCOUNTS_KEY, JSON.stringify(accounts));
}

export function useWallet() {
  const [accounts, setAccounts] = useState<WalletAccount[]>(() =>
    typeof window !== "undefined" ? loadAccounts() : []
  );
  const [activeKey, setActiveKey] = useState<string | null>(() =>
    typeof window !== "undefined" ? localStorage.getItem(ACTIVE_KEY) : null
  );
  const [connecting, setConnecting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Keep publicKey as the active account for backward-compat
  const publicKey = activeKey;

  // Persist active account
  useEffect(() => {
    if (activeKey) localStorage.setItem(ACTIVE_KEY, activeKey);
    else localStorage.removeItem(ACTIVE_KEY);
  }, [activeKey]);

  const connect = useCallback(async () => {
    setConnecting(true);
    setError(null);
    try {
      if (!window.freighter) throw new Error("Freighter wallet not installed. Get it at freighter.app");
      const connected = await window.freighter.isConnected();
      if (!connected) throw new Error("Please unlock your Freighter wallet");

      const key = await window.freighter.getPublicKey();

      setAccounts((prev) => {
        if (prev.find((a) => a.publicKey === key)) return prev;
        const next = [...prev, { publicKey: key, pnl: null }];
        saveAccounts(next);
        return next;
      });
      setActiveKey(key);
    } catch (err: any) {
      setError(err.message);
    } finally {
      setConnecting(false);
    }
  }, []);

  const switchAccount = useCallback((key: string) => {
    setActiveKey(key);
  }, []);

  const removeAccount = useCallback((key: string) => {
    setAccounts((prev) => {
      const next = prev.filter((a) => a.publicKey !== key);
      saveAccounts(next);
      return next;
    });
    setActiveKey((prev) => {
      if (prev !== key) return prev;
      const remaining = loadAccounts().filter((a) => a.publicKey !== key);
      const next = remaining[0]?.publicKey ?? null;
      if (next) localStorage.setItem(ACTIVE_KEY, next);
      else localStorage.removeItem(ACTIVE_KEY);
      return next;
    });
  }, []);

  const updatePnl = useCallback((key: string, pnl: number) => {
    setAccounts((prev) => {
      const next = prev.map((a) => (a.publicKey === key ? { ...a, pnl } : a));
      saveAccounts(next);
      return next;
    });
  }, []);

  const disconnect = useCallback(() => {
    setActiveKey(null);
    setAccounts([]);
    localStorage.removeItem(ACCOUNTS_KEY);
    localStorage.removeItem(ACTIVE_KEY);
  }, []);

  return {
    publicKey,
    accounts,
    activeKey,
    connecting,
    error,
    connect,
    switchAccount,
    removeAccount,
    updatePnl,
    disconnect,
  };
}

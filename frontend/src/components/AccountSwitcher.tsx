"use client";
import { useState, useRef, useEffect } from "react";
import { useWallet } from "../hooks/useWallet";

function abbrev(key: string) {
  return `${key.slice(0, 4)}…${key.slice(-4)}`;
}

function pnlDot(pnl: number | null) {
  if (pnl === null) return "bg-gray-400";
  return pnl >= 0 ? "bg-green-400" : "bg-red-400";
}

export default function AccountSwitcher() {
  const { accounts, activeKey, connect, switchAccount, removeAccount } = useWallet();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  // Close on outside click
  useEffect(() => {
    function handler(e: MouseEvent) {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    }
    document.addEventListener("mousedown", handler);
    return () => document.removeEventListener("mousedown", handler);
  }, []);

  if (accounts.length === 0) {
    return (
      <button
        onClick={connect}
        className="px-4 py-2 rounded-lg bg-indigo-600 hover:bg-indigo-500 text-white text-sm font-medium"
      >
        Connect Wallet
      </button>
    );
  }

  const active = accounts.find((a) => a.publicKey === activeKey) ?? accounts[0];

  return (
    <div ref={ref} className="relative">
      <button
        onClick={() => setOpen((o) => !o)}
        className="flex items-center gap-2 px-3 py-2 rounded-lg bg-gray-800 hover:bg-gray-700 text-white text-sm"
        aria-haspopup="listbox"
        aria-expanded={open}
      >
        <span className={`w-2 h-2 rounded-full ${pnlDot(active.pnl)}`} />
        {abbrev(active.publicKey)}
        <svg className="w-3 h-3 opacity-60" viewBox="0 0 10 6" fill="currentColor">
          <path d="M0 0l5 6 5-6z" />
        </svg>
      </button>

      {open && (
        <ul
          role="listbox"
          className="absolute right-0 mt-1 w-56 bg-gray-900 border border-gray-700 rounded-lg shadow-xl z-50 overflow-hidden"
        >
          {accounts.map((acc) => (
            <li
              key={acc.publicKey}
              role="option"
              aria-selected={acc.publicKey === activeKey}
              className={`flex items-center justify-between px-3 py-2 cursor-pointer hover:bg-gray-800 text-sm ${
                acc.publicKey === activeKey ? "bg-gray-800 font-semibold" : ""
              }`}
            >
              <button
                className="flex items-center gap-2 flex-1 text-left"
                onClick={() => { switchAccount(acc.publicKey); setOpen(false); }}
              >
                <span className={`w-2 h-2 rounded-full flex-shrink-0 ${pnlDot(acc.pnl)}`} />
                <span className="text-white">{abbrev(acc.publicKey)}</span>
                {acc.pnl !== null && (
                  <span className={acc.pnl >= 0 ? "text-green-400 ml-auto" : "text-red-400 ml-auto"}>
                    {acc.pnl >= 0 ? "+" : ""}{acc.pnl.toFixed(2)}
                  </span>
                )}
              </button>
              <button
                onClick={(e) => { e.stopPropagation(); removeAccount(acc.publicKey); }}
                className="ml-2 text-gray-500 hover:text-red-400 text-xs"
                aria-label={`Remove ${abbrev(acc.publicKey)}`}
              >
                ✕
              </button>
            </li>
          ))}
          <li className="border-t border-gray-700">
            <button
              onClick={() => { connect(); setOpen(false); }}
              className="w-full text-left px-3 py-2 text-indigo-400 hover:bg-gray-800 text-sm"
            >
              + Add account
            </button>
          </li>
        </ul>
      )}
    </div>
  );
}

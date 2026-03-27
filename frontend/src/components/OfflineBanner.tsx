"use client";
import { useOnlineStatus } from "../hooks/useOnlineStatus";

export default function OfflineBanner() {
  const online = useOnlineStatus();
  if (online) return null;
  return (
    <div
      role="alert"
      aria-live="assertive"
      className="fixed top-0 inset-x-0 z-50 flex items-center justify-center gap-2 bg-yellow-500 text-gray-950 text-sm font-medium py-2 px-4"
    >
      <span>⚠️</span>
      <span>You're offline — showing cached data. Bet submission is disabled.</span>
    </div>
  );
}

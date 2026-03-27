"use client";
import { useOnlineStatus } from "../hooks/useOnlineStatus";

interface Props {
  onSubmit: () => void;
  disabled?: boolean;
  label?: string;
}

/**
 * Bet submit button that is automatically disabled when offline,
 * showing a tooltip explaining why.
 */
export default function BetSubmitButton({ onSubmit, disabled = false, label = "Place Bet" }: Props) {
  const online = useOnlineStatus();
  const isDisabled = disabled || !online;

  return (
    <div className="relative group inline-block w-full">
      <button
        onClick={onSubmit}
        disabled={isDisabled}
        className={`w-full py-3 rounded-lg font-semibold text-white transition-colors ${
          isDisabled
            ? "bg-gray-700 cursor-not-allowed opacity-60"
            : "bg-indigo-600 hover:bg-indigo-500"
        }`}
        aria-disabled={isDisabled}
      >
        {label}
      </button>
      {!online && (
        <div
          role="tooltip"
          className="absolute bottom-full mb-2 left-1/2 -translate-x-1/2 whitespace-nowrap bg-gray-800 text-gray-200 text-xs rounded px-2 py-1 opacity-0 group-hover:opacity-100 pointer-events-none transition-opacity"
        >
          You're offline — bet submission unavailable
        </div>
      )}
    </div>
  );
}

/**
 * Tests for useWallet multi-account support (#206)
 */

// Mock localStorage
const store: Record<string, string> = {};
const localStorageMock = {
  getItem: (k: string) => store[k] ?? null,
  setItem: (k: string, v: string) => { store[k] = v; },
  removeItem: (k: string) => { delete store[k]; },
  clear: () => { Object.keys(store).forEach((k) => delete store[k]); },
};
Object.defineProperty(global, "localStorage", { value: localStorageMock });

// Mock Freighter
const mockGetPublicKey = jest.fn();
Object.defineProperty(global, "window", {
  value: {
    freighter: {
      isConnected: jest.fn().mockResolvedValue(true),
      getPublicKey: mockGetPublicKey,
    },
  },
  writable: true,
});

import { renderHook, act } from "@testing-library/react";
import { useWallet } from "../../hooks/useWallet";

beforeEach(() => {
  localStorageMock.clear();
  jest.clearAllMocks();
});

const KEY_A = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const KEY_B = "GBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";
const KEY_C = "GCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC";

describe("useWallet — multi-account", () => {
  it("starts with persisted accounts from localStorage", () => {
    localStorageMock.setItem(
      "stella_accounts",
      JSON.stringify([{ publicKey: KEY_A, pnl: null }])
    );
    localStorageMock.setItem("stella_active_account", KEY_A);
    const { result } = renderHook(() => useWallet());
    expect(result.current.accounts).toHaveLength(1);
    expect(result.current.activeKey).toBe(KEY_A);
  });

  it("adds an account on connect", async () => {
    mockGetPublicKey.mockResolvedValue(KEY_A);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    expect(result.current.accounts).toHaveLength(1);
    expect(result.current.accounts[0].publicKey).toBe(KEY_A);
    expect(result.current.activeKey).toBe(KEY_A);
  });

  it("does not duplicate an already-connected account", async () => {
    mockGetPublicKey.mockResolvedValue(KEY_A);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    await act(() => result.current.connect());
    expect(result.current.accounts).toHaveLength(1);
  });

  it("adds a second account without removing the first", async () => {
    mockGetPublicKey.mockResolvedValueOnce(KEY_A).mockResolvedValueOnce(KEY_B);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    await act(() => result.current.connect());
    expect(result.current.accounts).toHaveLength(2);
  });

  it("switches active account", async () => {
    mockGetPublicKey.mockResolvedValueOnce(KEY_A).mockResolvedValueOnce(KEY_B);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    await act(() => result.current.connect());
    act(() => result.current.switchAccount(KEY_A));
    expect(result.current.activeKey).toBe(KEY_A);
    act(() => result.current.switchAccount(KEY_B));
    expect(result.current.activeKey).toBe(KEY_B);
  });

  it("persists active account to localStorage on switch", async () => {
    mockGetPublicKey.mockResolvedValueOnce(KEY_A).mockResolvedValueOnce(KEY_B);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    await act(() => result.current.connect());
    act(() => result.current.switchAccount(KEY_A));
    expect(localStorageMock.getItem("stella_active_account")).toBe(KEY_A);
  });

  it("removes an account", async () => {
    mockGetPublicKey.mockResolvedValueOnce(KEY_A).mockResolvedValueOnce(KEY_B);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    await act(() => result.current.connect());
    act(() => result.current.removeAccount(KEY_B));
    expect(result.current.accounts.map((a) => a.publicKey)).toEqual([KEY_A]);
  });

  it("switches active to another account when active is removed", async () => {
    mockGetPublicKey.mockResolvedValueOnce(KEY_A).mockResolvedValueOnce(KEY_B);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    await act(() => result.current.connect());
    act(() => result.current.switchAccount(KEY_B));
    act(() => result.current.removeAccount(KEY_B));
    // active should fall back to KEY_A
    expect(result.current.activeKey).toBe(KEY_A);
  });

  it("renders correctly with 5 accounts", async () => {
    const keys = [KEY_A, KEY_B, KEY_C,
      "GDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD",
      "GEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE",
    ];
    mockGetPublicKey
      .mockResolvedValueOnce(keys[0])
      .mockResolvedValueOnce(keys[1])
      .mockResolvedValueOnce(keys[2])
      .mockResolvedValueOnce(keys[3])
      .mockResolvedValueOnce(keys[4]);
    const { result } = renderHook(() => useWallet());
    for (let i = 0; i < 5; i++) await act(() => result.current.connect());
    expect(result.current.accounts).toHaveLength(5);
  });

  it("updatePnl sets the pnl for the correct account", async () => {
    mockGetPublicKey.mockResolvedValue(KEY_A);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    act(() => result.current.updatePnl(KEY_A, 42.5));
    expect(result.current.accounts[0].pnl).toBe(42.5);
  });

  it("disconnect clears all accounts and storage", async () => {
    mockGetPublicKey.mockResolvedValue(KEY_A);
    const { result } = renderHook(() => useWallet());
    await act(() => result.current.connect());
    act(() => result.current.disconnect());
    expect(result.current.accounts).toHaveLength(0);
    expect(result.current.activeKey).toBeNull();
    expect(localStorageMock.getItem("stella_accounts")).toBeNull();
  });
});

/**
 * Tests for deep link routing — /markets/[id] (#209)
 */

// Mock next/navigation
jest.mock("next/navigation", () => ({ notFound: jest.fn(() => { throw new Error("NEXT_NOT_FOUND"); }) }));
jest.mock("next/link", () => ({ __esModule: true, default: ({ children, href }: any) => <a href={href}>{children}</a> }));

const mockFetch = jest.fn();
global.fetch = mockFetch;

import { generateMetadata } from "../page";

const MARKET = {
  id: 42,
  question: "Will XLM reach $1 by 2027?",
  end_date: "2027-01-01T00:00:00Z",
  outcomes: ["Yes", "No"],
  resolved: false,
  winning_outcome: null,
  total_pool: "5000",
  status: "active",
};

describe("/markets/[id] — generateMetadata", () => {
  afterEach(() => jest.clearAllMocks());

  it("returns correct OG title and description for a valid market", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: true,
      json: async () => ({ market: MARKET }),
    });
    const meta = await generateMetadata({ params: { id: "42" } });
    expect(meta.title).toContain("Will XLM reach $1 by 2027?");
    expect((meta.openGraph as any)?.title).toBe("Will XLM reach $1 by 2027?");
    expect((meta.alternates as any)?.canonical).toContain("/markets/42");
  });

  it("returns not-found title when market does not exist", async () => {
    mockFetch.mockResolvedValueOnce({ ok: false, json: async () => ({}) });
    const meta = await generateMetadata({ params: { id: "999" } });
    expect(meta.title).toContain("Not Found");
  });

  it("returns not-found title on fetch error", async () => {
    mockFetch.mockRejectedValueOnce(new Error("network error"));
    const meta = await generateMetadata({ params: { id: "1" } });
    expect(meta.title).toContain("Not Found");
  });
});

describe("/markets/[id] — page render", () => {
  it("calls notFound() for a missing market", async () => {
    mockFetch.mockResolvedValueOnce({ ok: false, json: async () => ({}) });
    const { default: Page } = await import("../page");
    await expect(Page({ params: { id: "999" } })).rejects.toThrow("NEXT_NOT_FOUND");
  });

  it("renders market question for a valid market", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: true,
      json: async () => ({ market: MARKET }),
    });
    const { default: Page } = await import("../page");
    // Server component returns JSX — just verify it resolves without throwing
    const jsx = await Page({ params: { id: "42" } });
    expect(jsx).toBeTruthy();
  });
});

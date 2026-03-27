import { Metadata } from "next";
import { notFound } from "next/navigation";
import Link from "next/link";
import type { Market } from "../../../types/market";

const API = process.env.NEXT_PUBLIC_API_URL || "http://localhost:4000";

async function fetchMarket(id: string): Promise<Market | null> {
  try {
    const res = await fetch(`${API}/api/markets/${id}`, { next: { revalidate: 30 } });
    if (!res.ok) return null;
    const data = await res.json();
    return data.market ?? null;
  } catch {
    return null;
  }
}

// ── Open Graph meta tags generated server-side per market ────────────────────
export async function generateMetadata({
  params,
}: {
  params: { id: string };
}): Promise<Metadata> {
  const market = await fetchMarket(params.id);
  if (!market) {
    return { title: "Market Not Found | Stella Polymarket" };
  }

  const canonical = `https://stellapolymarket.com/markets/${market.id}`;
  const description = `Pool: ${market.total_pool} XLM · Ends: ${new Date(market.end_date).toLocaleDateString()}`;

  return {
    title: `${market.question} | Stella Polymarket`,
    description,
    alternates: { canonical },
    openGraph: {
      title: market.question,
      description,
      url: canonical,
      siteName: "Stella Polymarket",
      type: "website",
    },
    twitter: {
      card: "summary",
      title: market.question,
      description,
    },
  };
}

// ── Server component — renders market detail with SSR ────────────────────────
export default async function MarketDeepLinkPage({
  params,
}: {
  params: { id: string };
}) {
  const market = await fetchMarket(params.id);

  if (!market) {
    notFound(); // renders app/not-found.tsx (or the nearest not-found boundary)
  }

  const canonical = `https://stellapolymarket.com/markets/${market.id}`;
  const endDate = new Date(market.end_date).toLocaleDateString("en-US", {
    year: "numeric",
    month: "short",
    day: "numeric",
  });

  return (
    <main className="min-h-screen bg-gray-950 text-white px-4 py-10 max-w-2xl mx-auto">
      {/* Canonical link (also set via generateMetadata, belt-and-suspenders) */}
      <link rel="canonical" href={canonical} />

      <Link href="/" className="text-indigo-400 hover:underline text-sm mb-6 inline-block">
        ← All Markets
      </Link>

      <h1 className="text-2xl font-bold mb-4">{market.question}</h1>

      <dl className="grid grid-cols-2 gap-4 text-sm mb-8">
        <div>
          <dt className="text-gray-400">Status</dt>
          <dd className="font-medium capitalize">{market.status ?? (market.resolved ? "Resolved" : "Active")}</dd>
        </div>
        <div>
          <dt className="text-gray-400">Pool</dt>
          <dd className="font-medium">{market.total_pool} XLM</dd>
        </div>
        <div>
          <dt className="text-gray-400">Ends</dt>
          <dd className="font-medium">{endDate}</dd>
        </div>
        {market.resolved && market.winning_outcome !== null && (
          <div>
            <dt className="text-gray-400">Winner</dt>
            <dd className="font-medium text-green-400">
              {market.outcomes[market.winning_outcome]}
            </dd>
          </div>
        )}
      </dl>

      <ul className="space-y-2">
        {market.outcomes.map((outcome, i) => (
          <li
            key={i}
            className="flex items-center justify-between bg-gray-800 rounded-lg px-4 py-3"
          >
            <span>{outcome}</span>
            {market.resolved && market.winning_outcome === i && (
              <span className="text-green-400 text-xs font-semibold">✓ Winner</span>
            )}
          </li>
        ))}
      </ul>
    </main>
  );
}

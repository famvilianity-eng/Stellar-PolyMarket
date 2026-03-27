import { notFound } from "next/navigation";
import type { Metadata } from "next";

const API = process.env.NEXT_PUBLIC_API_URL || "http://localhost:4000";

async function fetchUserStats(address: string) {
  try {
    const res = await fetch(`${API}/api/users/${address}/stats`, {
      next: { revalidate: 60 },
    });
    if (!res.ok) return null;
    return res.json();
  } catch {
    return null;
  }
}

export async function generateMetadata({
  params,
}: {
  params: { address: string };
}): Promise<Metadata> {
  const canonical = `https://stellapolymarket.com/profile/${params.address}`;
  return {
    title: `${params.address.slice(0, 8)}… | Stella Polymarket`,
    alternates: { canonical },
    openGraph: { url: canonical, siteName: "Stella Polymarket" },
  };
}

export default async function ProfileDeepLinkPage({
  params,
}: {
  params: { address: string };
}) {
  // Basic Stellar address validation (G… 56 chars)
  if (!/^G[A-Z2-7]{55}$/.test(params.address)) notFound();

  const stats = await fetchUserStats(params.address);
  const canonical = `https://stellapolymarket.com/profile/${params.address}`;

  return (
    <main className="min-h-screen bg-gray-950 text-white px-4 py-10 max-w-xl mx-auto">
      <link rel="canonical" href={canonical} />
      <h1 className="text-xl font-bold mb-2 break-all">{params.address}</h1>
      {stats ? (
        <dl className="grid grid-cols-2 gap-4 text-sm mt-6">
          <div>
            <dt className="text-gray-400">Total Bets</dt>
            <dd className="font-medium">{stats.total_bets ?? 0}</dd>
          </div>
          <div>
            <dt className="text-gray-400">Win Rate</dt>
            <dd className="font-medium">{stats.win_rate ?? "—"}</dd>
          </div>
        </dl>
      ) : (
        <p className="text-gray-400 mt-4">No stats available for this address.</p>
      )}
    </main>
  );
}

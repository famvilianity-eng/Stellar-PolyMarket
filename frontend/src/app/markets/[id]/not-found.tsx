export default function MarketNotFound() {
  return (
    <main className="min-h-screen bg-gray-950 text-white flex flex-col items-center justify-center gap-4">
      <h1 className="text-4xl font-bold">404</h1>
      <p className="text-gray-400">This market doesn't exist or has been removed.</p>
      <a href="/" className="text-indigo-400 hover:underline">← Back to Markets</a>
    </main>
  );
}

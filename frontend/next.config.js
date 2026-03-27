/** @type {import('next').NextConfig} */
const withPWA = require("next-pwa")({
  dest: "public",
  disable: process.env.NODE_ENV === "development",
  // network-first for API calls so fresh data is preferred when online
  runtimeCaching: [
    {
      urlPattern: /\/api\//,
      handler: "NetworkFirst",
      options: {
        cacheName: "api-cache",
        expiration: { maxEntries: 50, maxAgeSeconds: 300 },
      },
    },
    {
      urlPattern: /\/_next\/static\//,
      handler: "CacheFirst",
      options: { cacheName: "static-assets" },
    },
    {
      urlPattern: /\/_next\/image/,
      handler: "CacheFirst",
      options: { cacheName: "image-cache" },
    },
  ],
});

const nextConfig = {
  env: {
    NEXT_PUBLIC_API_URL: process.env.NEXT_PUBLIC_API_URL || "http://localhost:4000",
  },
};

module.exports = withPWA(nextConfig);

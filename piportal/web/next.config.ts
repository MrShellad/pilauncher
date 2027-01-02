import path from "node:path";
import type { NextConfig } from "next";

const apiUpstream = process.env.PIPORTAL_INTERNAL_API_URL || "http://127.0.0.1:4100";

const nextConfig: NextConfig = {
  output: "standalone",
  outputFileTracingRoot: path.join(__dirname, ".."),
  devIndicators: false,
  transpilePackages: ["@piportal/ore-ui-web"],
  experimental: {
    externalDir: true,
    proxyTimeout: 120_000,
  },
  images: {
    unoptimized: true,
  },
  async rewrites() {
    return [
      {
        source: "/api/:path*",
        destination: `${apiUpstream}/api/:path*`,
      },
      {
        source: "/dl/:path*",
        destination: `${apiUpstream}/dl/:path*`,
      },
      {
        source: "/media/:path*",
        destination: `${apiUpstream}/media/:path*`,
      },
    ];
  },
};

export default nextConfig;

import type { NextConfig } from "next";

const apiUpstream = process.env.PIPORTAL_INTERNAL_API_URL || "http://127.0.0.1:4100";

const nextConfig: NextConfig = {
  devIndicators: false,
  transpilePackages: ["@piportal/ore-ui-web"],
  experimental: {
    externalDir: true,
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
    ];
  },
};

export default nextConfig;

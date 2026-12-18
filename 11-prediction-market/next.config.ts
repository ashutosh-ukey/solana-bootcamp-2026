import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  serverExternalPackages: ["ws"],
  experimental: {
    agentUpgrade: "security",
  },
};

export default nextConfig;

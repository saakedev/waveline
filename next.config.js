/** @type {import('next').NextConfig} */
const nextConfig = {
  // /visualizer was a duplicate of /live.
  async redirects() {
    return [{ source: '/visualizer', destination: '/live', permanent: true }];
  },
  serverExternalPackages: [],
  webpack: (config, { isServer }) => {
    // Prevent ethereum/web3 conflicts
    if (!isServer) {
      config.resolve.fallback = {
        ...config.resolve.fallback,
        fs: false,
        net: false,
        tls: false,
      };
    }
    return config;
  },
  images: {
    remotePatterns: [
      {
        protocol: 'https',
        hostname: 'i.scdn.co',
        port: '',
        pathname: '/image/**',
      },
      {
        protocol: 'https',
        hostname: 'mosaic.scdn.co',
        port: '',
        pathname: '/**',
      },
      {
        protocol: 'https',
        hostname: 'lineup-images.scdn.co',
        port: '',
        pathname: '/**',
      },
    ],
  },
};

module.exports = nextConfig;
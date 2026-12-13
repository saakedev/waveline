import type { Metadata } from "next";
import { Geist, Geist_Mono } from "next/font/google";
import "./globals.css";



const geistSans = Geist({
  variable: "--font-geist-sans",
  subsets: ["latin"],
});

const geistMono = Geist_Mono({
  variable: "--font-geist-mono",
  subsets: ["latin"],
});

export const metadata: Metadata = {
  title: "Waveline: canvas visuals for Spotify",
  description: "Sign in with Spotify Premium, play a track and watch it as one of six canvas visual modes in your browser.",
  openGraph: {
    title: "Waveline: canvas visuals for Spotify",
    description: "Sign in with Spotify Premium, play a track and watch it as one of six canvas visual modes in your browser.",
    type: "website",
  },
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head>
        <script
          dangerouslySetInnerHTML={{
            __html: `
              // Prevent ethereum property conflicts from browser extensions
              (function() {
                if (typeof window !== 'undefined') {
                  // Store original ethereum if it exists
                  const originalEthereum = window.ethereum;
                  
                  // Override Object.defineProperty for ethereum specifically
                  const originalDefineProperty = Object.defineProperty;
                  Object.defineProperty = function(obj, prop, descriptor) {
                    if (obj === window && prop === 'ethereum') {
                      // Silently ignore ethereum redefinition attempts
                      return obj;
                    }
                    return originalDefineProperty.call(this, obj, prop, descriptor);
                  };
                  
                  // Also prevent direct assignment errors
                  try {
                    Object.defineProperty(window, 'ethereum', {
                      get: function() { return originalEthereum; },
                      set: function(value) { return value; },
                      configurable: true,
                      enumerable: true
                    });
                  } catch (e) {
                    // Ignore if we can't override
                  }
                }
              })();
            `,
          }}
        />
      </head>
      <body
        className={`${geistSans.variable} ${geistMono.variable} antialiased`}
        suppressHydrationWarning
      >
        {children}
      </body>
    </html>
  );
}

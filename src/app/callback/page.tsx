'use client';

import { useEffect, useRef, useState, Suspense } from 'react';
import Link from 'next/link';
import { useRouter, useSearchParams } from 'next/navigation';

type Status =
  | { kind: 'working'; message: string }
  | { kind: 'failed'; message: string };

function CallbackContent() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const [status, setStatus] = useState<Status>({ kind: 'working', message: 'Finishing sign-in...' });
  const started = useRef(false);

  useEffect(() => {
    // The authorization code is single-use, so never send it twice
    // (React may run effects twice in development).
    if (started.current) return;
    started.current = true;

    const finishSignIn = async () => {
      const code = searchParams.get('code');
      const state = searchParams.get('state');
      const spotifyError = searchParams.get('error');

      if (spotifyError) {
        setStatus({
          kind: 'failed',
          message: spotifyError === 'access_denied'
            ? 'Spotify sign-in was cancelled.'
            : 'Spotify could not complete the sign-in.',
        });
        return;
      }

      if (!code || !state) {
        setStatus({ kind: 'failed', message: 'This sign-in link is incomplete.' });
        return;
      }

      try {
        const response = await fetch('/api/spotify-auth', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ code, state }),
        });
        const body = await response.json().catch(() => null);

        if (response.ok && body?.success) {
          setStatus({ kind: 'working', message: 'Signed in. Opening the player...' });
          router.replace('/live');
          return;
        }

        setStatus({ kind: 'failed', message: body?.error || 'Sign-in failed.' });
      } catch {
        setStatus({ kind: 'failed', message: 'Could not reach the server. Check your connection.' });
      }
    };

    finishSignIn();
  }, [searchParams, router]);

  return (
    <div className="flex items-center justify-center min-h-screen bg-gradient-to-br from-purple-900 via-blue-900 to-indigo-900">
      <div className="text-center text-white px-4" role="status" aria-live="polite">
        {status.kind === 'working' ? (
          <div className="w-8 h-8 border-2 border-white/30 border-t-white rounded-full animate-spin mx-auto mb-4" aria-hidden="true"></div>
        ) : null}
        <p>{status.message}</p>
        {status.kind === 'failed' ? (
          <Link href="/live" className="inline-block mt-6 px-5 py-2 rounded-lg bg-white/10 hover:bg-white/20 border border-white/20">
            Try again
          </Link>
        ) : null}
      </div>
    </div>
  );
}

export default function CallbackPage() {
  return (
    <Suspense fallback={
      <div className="flex items-center justify-center min-h-screen bg-gradient-to-br from-purple-900 via-blue-900 to-indigo-900">
        <div className="text-center text-white">
          <div className="w-8 h-8 border-2 border-white/30 border-t-white rounded-full animate-spin mx-auto mb-4"></div>
          <p>Loading...</p>
        </div>
      </div>
    }>
      <CallbackContent />
    </Suspense>
  );
}

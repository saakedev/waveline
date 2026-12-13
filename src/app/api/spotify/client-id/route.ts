import { NextResponse } from 'next/server';
import { AUTH_NOT_CONFIGURED_MESSAGE, missingAuthConfig } from '@/lib/auth';

// The client ID is public, but only hand it out when the whole sign-in flow
// (client secret and session secret included) is configured, so the UI never
// starts a sign-in that cannot finish.
export async function GET() {
  const missing = missingAuthConfig();

  if (missing.length > 0) {
    console.error(`Spotify sign-in is not configured (missing ${missing.join(', ')})`);
    return NextResponse.json({ error: AUTH_NOT_CONFIGURED_MESSAGE }, { status: 500 });
  }

  return NextResponse.json({ clientId: process.env.SPOTIFY_CLIENT_ID });
}

import { NextRequest, NextResponse } from 'next/server';
import { cookies } from 'next/headers';
import {
  OAUTH_STATE_COOKIE,
  assertAuthConfig,
  authConfigErrorResponse,
  getRedirectUri,
  oauthStateMatches,
  setAuthCookie,
  spotifyBasicAuthHeader,
} from '@/lib/auth';

// Finishes the Spotify sign-in: checks `state`, then exchanges the code.
export async function POST(request: NextRequest) {
  try {
    assertAuthConfig();

    const { code, state } = await request.json();
    const cookieStore = await cookies();
    const expectedState = cookieStore.get(OAUTH_STATE_COOKIE)?.value;
    // The state is single-use whatever happens next.
    cookieStore.delete(OAUTH_STATE_COOKIE);

    if (!oauthStateMatches(expectedState, state)) {
      return NextResponse.json(
        { error: 'This sign-in link expired or was not started here. Please connect again.' },
        { status: 400 }
      );
    }

    if (typeof code !== 'string' || code.length === 0) {
      return NextResponse.json({ error: 'Missing authorization code' }, { status: 400 });
    }

    // Exchange authorization code for access token
    const tokenResponse = await fetch('https://accounts.spotify.com/api/token', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/x-www-form-urlencoded',
        'Authorization': spotifyBasicAuthHeader(),
      },
      body: new URLSearchParams({
        grant_type: 'authorization_code',
        code,
        redirect_uri: getRedirectUri(request),
      }),
    });

    if (!tokenResponse.ok) {
      console.error('Spotify code exchange failed:', tokenResponse.status, await tokenResponse.text());
      return NextResponse.json({ error: 'Spotify did not accept the sign-in. Please connect again.' }, { status: 400 });
    }

    const tokenData = await tokenResponse.json();

    // Store tokens in a signed, httpOnly cookie
    await setAuthCookie({
      access_token: tokenData.access_token,
      refresh_token: tokenData.refresh_token,
      expires_at: Date.now() + (tokenData.expires_in * 1000),
    });

    return NextResponse.json({ success: true });

  } catch (error) {
    const configResponse = authConfigErrorResponse(error);
    if (configResponse) return configResponse;
    console.error('Authentication error:', error);
    return NextResponse.json({ error: 'Authentication failed' }, { status: 500 });
  }
}

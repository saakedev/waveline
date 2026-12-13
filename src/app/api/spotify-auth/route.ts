import { NextRequest, NextResponse } from 'next/server';
import { assertAuthConfig, authConfigErrorResponse, setAuthCookie, spotifyBasicAuthHeader } from '@/lib/auth';

export async function POST(request: NextRequest) {
  try {
    assertAuthConfig();

    const { code, redirectUri } = await request.json();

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
        redirect_uri: redirectUri,
      }),
    });

    if (!tokenResponse.ok) {
      const error = await tokenResponse.text();
      return NextResponse.json({ error: 'Failed to exchange code for token', details: error }, { status: 400 });
    }

    const tokenData = await tokenResponse.json();

    // Store tokens in a signed, httpOnly cookie
    const tokens = {
      access_token: tokenData.access_token,
      refresh_token: tokenData.refresh_token,
      expires_at: Date.now() + (tokenData.expires_in * 1000),
    };

    await setAuthCookie(tokens);

    return NextResponse.json({ success: true });

  } catch (error) {
    const configResponse = authConfigErrorResponse(error);
    if (configResponse) return configResponse;
    console.error('Authentication error:', error);
    return NextResponse.json({ error: 'Authentication failed' }, { status: 500 });
  }
}

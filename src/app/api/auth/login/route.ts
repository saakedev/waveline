import { NextRequest, NextResponse } from 'next/server';
import {
  OAUTH_STATE_COOKIE,
  assertAuthConfig,
  authConfigErrorResponse,
  createOAuthState,
  getRedirectUri,
} from '@/lib/auth';

const SCOPES = [
  'streaming',
  'user-read-playback-state',
  'user-modify-playback-state',
  'user-read-currently-playing',
  'user-read-private',
].join(' ');

// Starts the Spotify sign-in. The `state` value is kept in a short-lived
// httpOnly cookie and checked again when Spotify sends the user back.
export async function GET(request: NextRequest) {
  try {
    assertAuthConfig();
  } catch (error) {
    return authConfigErrorResponse(error)!;
  }

  const state = createOAuthState();
  const authorizeUrl = new URL('https://accounts.spotify.com/authorize');
  authorizeUrl.search = new URLSearchParams({
    client_id: process.env.SPOTIFY_CLIENT_ID!,
    response_type: 'code',
    redirect_uri: getRedirectUri(request),
    scope: SCOPES,
    state,
    show_dialog: 'true',
  }).toString();

  const response = NextResponse.redirect(authorizeUrl.toString());
  response.cookies.set(OAUTH_STATE_COOKIE, state, {
    httpOnly: true,
    secure: process.env.NODE_ENV === 'production',
    sameSite: 'lax',
    maxAge: 60 * 10, // 10 minutes to finish signing in
    path: '/',
  });
  return response;
}

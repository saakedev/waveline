import { SignJWT, jwtVerify } from 'jose';
import { cookies } from 'next/headers';
import { NextResponse, type NextRequest } from 'next/server';
import { randomBytes, timingSafeEqual } from 'crypto';

/**
 * Server configuration for Spotify sign-in. Every value comes from the
 * environment; there are no built-in fallbacks. See .env.example.
 */
export class AuthConfigError extends Error {
  constructor(public readonly missing: string[]) {
    super(`Spotify sign-in is not configured on this server (missing ${missing.join(', ')})`);
    this.name = 'AuthConfigError';
  }
}

const REQUIRED_AUTH_ENV = ['SPOTIFY_CLIENT_ID', 'SPOTIFY_CLIENT_SECRET', 'NEXTAUTH_SECRET'] as const;

/** Names of the required sign-in variables that are not set. */
export function missingAuthConfig(): string[] {
  return REQUIRED_AUTH_ENV.filter((name) => !process.env[name]);
}

/** Throws AuthConfigError unless every sign-in variable is set. */
export function assertAuthConfig(): void {
  const missing = missingAuthConfig();
  if (missing.length > 0) {
    throw new AuthConfigError(missing);
  }
}

/** JSON body returned when the server is missing sign-in configuration. */
export const AUTH_NOT_CONFIGURED_MESSAGE =
  'Spotify sign-in is not configured on this server. The site owner needs to set SPOTIFY_CLIENT_ID, SPOTIFY_CLIENT_SECRET and NEXTAUTH_SECRET.';

/** A 500 response for AuthConfigError, or null for any other error. */
export function authConfigErrorResponse(error: unknown): NextResponse | null {
  if (error instanceof AuthConfigError) {
    console.error(error.message);
    return NextResponse.json({ error: AUTH_NOT_CONFIGURED_MESSAGE }, { status: 500 });
  }
  return null;
}

function getSessionSecret(): Uint8Array {
  const secret = process.env.NEXTAUTH_SECRET;
  if (!secret) {
    throw new AuthConfigError(['NEXTAUTH_SECRET']);
  }
  return new TextEncoder().encode(secret);
}

function getSpotifyCredentials(): { clientId: string; clientSecret: string } {
  const clientId = process.env.SPOTIFY_CLIENT_ID;
  const clientSecret = process.env.SPOTIFY_CLIENT_SECRET;
  const missing = [
    ...(clientId ? [] : ['SPOTIFY_CLIENT_ID']),
    ...(clientSecret ? [] : ['SPOTIFY_CLIENT_SECRET']),
  ];
  if (!clientId || !clientSecret) {
    throw new AuthConfigError(missing);
  }
  return { clientId, clientSecret };
}

/** Basic auth header value for Spotify's token endpoint. */
export function spotifyBasicAuthHeader(): string {
  const { clientId, clientSecret } = getSpotifyCredentials();
  return `Basic ${Buffer.from(`${clientId}:${clientSecret}`).toString('base64')}`;
}

/**
 * The redirect URI sent to Spotify. It is always computed on the server
 * (never taken from the client) and must be registered in the Spotify
 * dashboard. SPOTIFY_REDIRECT_URI overrides the default `<origin>/callback`.
 */
export function getRedirectUri(request: NextRequest): string {
  return process.env.SPOTIFY_REDIRECT_URI || `${request.nextUrl.origin}/callback`;
}

export const OAUTH_STATE_COOKIE = 'spotify-oauth-state';

/** A fresh, unguessable OAuth `state` value. */
export function createOAuthState(): string {
  return randomBytes(32).toString('base64url');
}

/** Constant-time comparison of the returned `state` with the cookie copy. */
export function oauthStateMatches(expected: string | undefined, received: unknown): boolean {
  if (!expected || typeof received !== 'string' || received.length === 0) {
    return false;
  }
  const a = Buffer.from(expected);
  const b = Buffer.from(received);
  return a.length === b.length && timingSafeEqual(a, b);
}

export interface SpotifyTokens {
  access_token: string;
  refresh_token: string;
  expires_at: number;
}

// Note: this signs the session (HS256); it does not encrypt it.
export async function signTokens(tokens: SpotifyTokens): Promise<string> {
  return await new SignJWT({ ...tokens })
    .setProtectedHeader({ alg: 'HS256' })
    .setIssuedAt()
    .setExpirationTime('7d')
    .sign(getSessionSecret());
}

export async function verifyTokens(signedTokens: string): Promise<SpotifyTokens | null> {
  const secret = getSessionSecret();
  try {
    const { payload } = await jwtVerify(signedTokens, secret);
    return payload as unknown as SpotifyTokens;
  } catch {
    return null;
  }
}

export async function setAuthCookie(tokens: SpotifyTokens) {
  const signedTokens = await signTokens(tokens);
  const cookieStore = await cookies();

  cookieStore.set('spotify-auth', signedTokens, {
    httpOnly: true,
    secure: process.env.NODE_ENV === 'production',
    sameSite: 'lax',
    maxAge: 60 * 60 * 24 * 7, // 7 days
    path: '/'
  });
}

export async function getAuthCookie(): Promise<SpotifyTokens | null> {
  const cookieStore = await cookies();
  const signedTokens = cookieStore.get('spotify-auth')?.value;

  if (!signedTokens) {
    return null;
  }

  return await verifyTokens(signedTokens);
}

export async function clearAuthCookie() {
  const cookieStore = await cookies();
  cookieStore.delete('spotify-auth');
}

export async function refreshSpotifyToken(refreshToken: string): Promise<SpotifyTokens | null> {
  const authorization = spotifyBasicAuthHeader();

  try {
    const response = await fetch('https://accounts.spotify.com/api/token', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/x-www-form-urlencoded',
        'Authorization': authorization,
      },
      body: new URLSearchParams({
        grant_type: 'refresh_token',
        refresh_token: refreshToken,
      }),
    });

    if (!response.ok) {
      return null;
    }

    const data = await response.json();

    return {
      access_token: data.access_token,
      refresh_token: data.refresh_token || refreshToken, // Keep old refresh token if new one not provided
      expires_at: Date.now() + (data.expires_in * 1000),
    };
  } catch {
    return null;
  }
}

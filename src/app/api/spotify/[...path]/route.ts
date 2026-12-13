import { NextRequest, NextResponse } from 'next/server';
import {
  authConfigErrorResponse,
  clearAuthCookie,
  getAuthCookie,
  refreshSpotifyToken,
  setAuthCookie,
  type SpotifyTokens,
} from '@/lib/auth';

type Method = 'GET' | 'POST' | 'PUT' | 'DELETE';

// Exact Spotify Web API paths this proxy may call, and with which methods.
// Anything else is rejected before a request leaves the server.
const ALLOWED: Record<string, readonly Method[]> = {
  'me/player': ['GET', 'PUT'],
  'me/player/currently-playing': ['GET'],
  'me/player/play': ['PUT'],
  'me/player/pause': ['PUT'],
  'me/player/next': ['POST'],
  'me/player/previous': ['POST'],
  'me/player/volume': ['PUT'],
  'me/top/tracks': ['GET'],
  'me/playlists': ['GET'],
  'search': ['GET'],
};

const SEGMENT = /^[a-z][a-z_-]*$/i;

/** The joined path if every segment is plain and the path/method pair is allowed. */
function allowedPath(segments: string[], method: Method): string | null {
  if (segments.length === 0 || !segments.every((s) => SEGMENT.test(s))) {
    return null;
  }
  const path = segments.join('/');
  return ALLOWED[path]?.includes(method) ? path : null;
}

/** Query parameters with safe names and bounded values. */
function safeQuery(request: NextRequest): string {
  const searchParams = new URLSearchParams();
  for (const [key, value] of request.nextUrl.searchParams.entries()) {
    if (/^[a-zA-Z_][a-zA-Z0-9_]*$/.test(key) && value.length < 1000) {
      searchParams.set(key, value);
    }
  }
  const query = searchParams.toString();
  return query ? `?${query}` : '';
}

function callSpotify(url: string, tokens: SpotifyTokens, method: Method, body: string | undefined) {
  return fetch(url, {
    method,
    body,
    headers: {
      'Authorization': `Bearer ${tokens.access_token}`,
      'Content-Type': 'application/json',
    },
  });
}

/** Pass Spotify's response through; some player endpoints answer with an empty body. */
async function relay(response: Response): Promise<NextResponse> {
  if (response.status === 204 || response.status === 304) {
    return new NextResponse(null, { status: response.status });
  }
  const text = await response.text();
  if (!text) {
    return new NextResponse(null, { status: response.status });
  }
  try {
    return NextResponse.json(JSON.parse(text), { status: response.status });
  } catch {
    return new NextResponse(text, {
      status: response.status,
      headers: { 'Content-Type': response.headers.get('Content-Type') ?? 'text/plain' },
    });
  }
}

async function handle(request: NextRequest, segments: string[], method: Method) {
  const path = allowedPath(segments, method);
  if (!path) {
    return NextResponse.json({ error: 'This Spotify endpoint is not available' }, { status: 403 });
  }
  const url = `https://api.spotify.com/v1/${path}${safeQuery(request)}`;

  try {
    let tokens = await getAuthCookie();

    if (!tokens) {
      return NextResponse.json({ error: 'Not authenticated' }, { status: 401 });
    }

    if (Date.now() >= tokens.expires_at) {
      const refreshedTokens = await refreshSpotifyToken(tokens.refresh_token);

      if (!refreshedTokens) {
        await clearAuthCookie();
        return NextResponse.json({ error: 'Token refresh failed' }, { status: 401 });
      }

      tokens = refreshedTokens;
      await setAuthCookie(tokens);
    }

    // Read the body once: a request body stream can only be consumed one time,
    // and the 401 retry below needs to send it again.
    const body = method === 'GET' ? undefined : (await request.text()) || undefined;

    const spotifyResponse = await callSpotify(url, tokens, method, body);

    // If we get a 401, refresh the token and retry once
    if (spotifyResponse.status === 401) {
      const refreshedTokens = await refreshSpotifyToken(tokens.refresh_token);

      if (!refreshedTokens) {
        await clearAuthCookie();
        return NextResponse.json({ error: 'Authentication expired' }, { status: 401 });
      }

      await setAuthCookie(refreshedTokens);
      return relay(await callSpotify(url, refreshedTokens, method, body));
    }

    return relay(spotifyResponse);

  } catch (error) {
    const configResponse = authConfigErrorResponse(error);
    if (configResponse) return configResponse;
    // Log details server-side; return a generic error to the client
    console.error('Spotify proxy error:', {
      error: error instanceof Error ? error.message : 'Unknown error',
      path,
    });
    return NextResponse.json({ error: 'Service temporarily unavailable' }, { status: 500 });
  }
}

type RouteContext = { params: Promise<{ path: string[] }> };

export async function GET(request: NextRequest, { params }: RouteContext) {
  return handle(request, (await params).path, 'GET');
}

export async function POST(request: NextRequest, { params }: RouteContext) {
  return handle(request, (await params).path, 'POST');
}

export async function PUT(request: NextRequest, { params }: RouteContext) {
  return handle(request, (await params).path, 'PUT');
}

export async function DELETE(request: NextRequest, { params }: RouteContext) {
  return handle(request, (await params).path, 'DELETE');
}

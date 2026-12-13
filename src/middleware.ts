import { NextResponse } from 'next/server';
import type { NextRequest } from 'next/server';

/** True when the Origin header's host is exactly this site's host. */
function isSameOrigin(origin: string, request: NextRequest): boolean {
  let originHost: string;
  try {
    originHost = new URL(origin).host;
  } catch {
    return false;
  }
  const hosts = [request.headers.get('host'), request.headers.get('x-forwarded-host')];
  return hosts.some((host) => host !== null && host === originHost);
}

export function middleware(request: NextRequest) {
  // The API is only for this site's own pages. Browsers send an Origin header
  // on cross-site requests; reject any that is not an exact match.
  const origin = request.headers.get('origin');
  if (origin && !isSameOrigin(origin, request)) {
    return NextResponse.json({ error: 'Forbidden' }, { status: 403 });
  }

  const response = NextResponse.next();
  response.headers.set('X-Content-Type-Options', 'nosniff');
  response.headers.set('X-Frame-Options', 'DENY');
  response.headers.set('Referrer-Policy', 'strict-origin-when-cross-origin');
  return response;
}

export const config = {
  matcher: '/api/:path*',
};

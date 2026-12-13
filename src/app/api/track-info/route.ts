import { NextRequest, NextResponse } from 'next/server';
import { authConfigErrorResponse, getAuthCookie } from '@/lib/auth';
import { clientIp, rateLimit } from '@/lib/rateLimit';

// A current, fast Gemini model. Override with GEMINI_MODEL when Google
// retires it (see https://ai.google.dev/gemini-api/docs/models).
const DEFAULT_GEMINI_MODEL = 'gemini-3.5-flash-lite';

// Each call spends Gemini quota, so keep it to signed-in listeners and a
// handful of requests per minute per IP.
const LIMIT_PER_MINUTE = 10;

const SHAPES = ['circle', 'triangle', 'square', 'star', 'hexagon'] as const;
const FLOWS = ['radial', 'spiral', 'wave', 'explosion', 'organic'] as const;
const HEX = /^#[0-9a-f]{6}$/i;

/** Shown to the listener whenever no real analysis could be made. */
function unavailable(reason: string, status = 503) {
  return NextResponse.json({ available: false, reason }, { status });
}

/** Track metadata trimmed to a safe length, with quotes and line breaks removed. */
function clean(value: unknown): string {
  return typeof value === 'string' ? value.replace(/["\r\n\\]/g, ' ').trim().slice(0, 200) : '';
}

function num(value: unknown, min: number, max: number): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? Math.max(min, Math.min(max, value)) : null;
}

function word(value: unknown): string | null {
  return typeof value === 'string' && value.trim() ? value.trim().slice(0, 60) : null;
}

function oneOf<T extends string>(value: unknown, options: readonly T[]): T | null {
  return typeof value === 'string' && (options as readonly string[]).includes(value) ? (value as T) : null;
}

function color(value: unknown): string | null {
  return typeof value === 'string' && HEX.test(value) ? value : null;
}

/** The model's JSON, keeping only well-formed fields; null if anything essential is missing. */
function validate(raw: unknown) {
  if (!raw || typeof raw !== 'object') return null;
  const r = raw as Record<string, unknown>;
  const dna = (r.visualDNA ?? {}) as Record<string, unknown>;

  const result = {
    available: true as const,
    source: 'gemini-estimate' as const,
    energy: num(r.energy, 0, 1),
    valence: num(r.valence, 0, 1),
    tempo: num(r.tempo, 40, 220),
    danceability: num(r.danceability, 0, 1),
    genre: word(r.genre),
    mood: word(r.mood),
    description: word(r.description),
    visualDNA: {
      primaryColor: color(dna.primaryColor),
      secondaryColor: color(dna.secondaryColor),
      accentColor: color(dna.accentColor),
      particleShape: oneOf(dna.particleShape, SHAPES),
      particleSpeed: num(dna.particleSpeed, 0.1, 2),
      particleSize: num(dna.particleSize, 0.5, 3),
      flowPattern: oneOf(dna.flowPattern, FLOWS),
      complexity: num(dna.complexity, 1, 10),
      brightness: num(dna.brightness, 0.3, 1),
    },
  };

  const v = result.visualDNA;
  if (result.energy === null || result.tempo === null || !v.primaryColor || !v.secondaryColor || !v.accentColor) {
    return null;
  }
  return {
    ...result,
    visualDNA: {
      primaryColor: v.primaryColor,
      secondaryColor: v.secondaryColor,
      accentColor: v.accentColor,
      particleShape: v.particleShape ?? 'circle',
      particleSpeed: v.particleSpeed ?? 1,
      particleSize: v.particleSize ?? 1.5,
      flowPattern: v.flowPattern ?? 'radial',
      complexity: v.complexity ?? 5,
      brightness: v.brightness ?? 0.8,
    },
  };
}

export async function POST(request: NextRequest) {
  const limited = rateLimit(`track-info:${clientIp(request)}`, LIMIT_PER_MINUTE, 60_000);
  if (!limited.ok) {
    return NextResponse.json(
      { available: false, reason: 'Too many requests. Try again in a minute.' },
      { status: 429, headers: { 'Retry-After': String(limited.retryAfterSeconds) } }
    );
  }

  try {
    if (!(await getAuthCookie())) {
      return unavailable('Sign in with Spotify first', 401);
    }
  } catch (error) {
    return authConfigErrorResponse(error) ?? unavailable('Authentication failed', 500);
  }

  const apiKey = process.env.GEMINI_API_KEY;
  if (!apiKey) {
    return unavailable('Track analysis is turned off on this server (no GEMINI_API_KEY).');
  }
  const model = process.env.GEMINI_MODEL || DEFAULT_GEMINI_MODEL;

  let body: Record<string, unknown>;
  try {
    body = await request.json();
  } catch {
    return unavailable('Invalid request', 400);
  }
  const trackName = clean(body.trackName);
  const artists = clean(body.artists);
  const album = clean(body.album);
  if (!trackName) {
    return unavailable('Missing track name', 400);
  }

  const prompt = `You are given only a song's title, artist and album; you cannot hear it.
Estimate its character and propose colours for a visualizer. Reply with JSON only.

Song: "${trackName}" by ${artists || 'unknown artist'}
Album: ${album || 'unknown'}

JSON shape:
{
  "energy": number 0-1,
  "valence": number 0-1 (positivity),
  "tempo": number (BPM estimate),
  "danceability": number 0-1,
  "genre": short string,
  "mood": one word,
  "description": 2-4 words,
  "visualDNA": {
    "primaryColor": "#rrggbb",
    "secondaryColor": "#rrggbb",
    "accentColor": "#rrggbb",
    "particleShape": one of ${SHAPES.join(', ')},
    "particleSpeed": number 0.1-2,
    "particleSize": number 0.5-3,
    "flowPattern": one of ${FLOWS.join(', ')},
    "complexity": number 1-10,
    "brightness": number 0.3-1
  }
}`;

  try {
    const response = await fetch(
      `https://generativelanguage.googleapis.com/v1beta/models/${encodeURIComponent(model)}:generateContent`,
      {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'x-goog-api-key': apiKey,
        },
        body: JSON.stringify({
          contents: [{ parts: [{ text: prompt }] }],
          generationConfig: { responseMimeType: 'application/json', temperature: 0.4 },
        }),
        signal: AbortSignal.timeout(15_000),
      }
    );

    if (!response.ok) {
      console.error(`Gemini ${model} returned ${response.status}: ${(await response.text()).slice(0, 500)}`);
      return unavailable('Track analysis is unavailable right now.', 502);
    }

    const data = await response.json();
    const text: unknown = data?.candidates?.[0]?.content?.parts?.[0]?.text;
    const jsonText = typeof text === 'string' ? text.match(/\{[\s\S]*\}/)?.[0] : undefined;
    const info = jsonText ? validate(JSON.parse(jsonText)) : null;

    if (!info) {
      console.error(`Gemini ${model} returned an unusable analysis`);
      return unavailable('Track analysis is unavailable right now.', 502);
    }

    return NextResponse.json({ ...info, model });
  } catch (error) {
    console.error('Track analysis error:', error instanceof Error ? error.message : error);
    return unavailable('Track analysis is unavailable right now.', 502);
  }
}

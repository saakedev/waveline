import Link from 'next/link';

const MODES = [
  { name: 'Generative', desc: 'A particle field, coloured by the optional track analysis' },
  { name: 'Kaleidoscope', desc: 'Mirrored segments around the centre' },
  { name: 'Network', desc: 'Nodes and links that light up with the level' },
  { name: 'Plasma', desc: 'A shifting colour field' },
  { name: 'Fractal tree', desc: 'Branching trees that sway with the level' },
  { name: 'Liquid', desc: 'Drops that swell and join' },
];

export default function Home() {
  return (
    <main className="min-h-screen bg-neutral-950 text-neutral-100">
      <div className="mx-auto max-w-3xl px-6 py-20 sm:py-28">
        <p className="font-mono text-xs uppercase tracking-[0.2em] text-emerald-400">Waveline</p>
        <h1 className="mt-4 text-4xl font-semibold tracking-tight sm:text-5xl">
          Canvas visuals for what you play on Spotify.
        </h1>
        <p className="mt-6 max-w-2xl text-lg leading-relaxed text-neutral-300">
          Sign in with Spotify, start a track, and pick one of six visual modes. The player
          controls playback through your Spotify account and draws the visuals in your browser.
        </p>

        <div className="mt-10 flex flex-wrap items-center gap-4">
          <Link
            href="/live"
            className="inline-flex items-center rounded-lg bg-emerald-500 px-6 py-3 font-medium text-neutral-950 transition-colors hover:bg-emerald-400 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-300"
          >
            Open the player
          </Link>
          <span className="text-sm text-neutral-400">Needs a Spotify Premium account.</span>
        </div>

        <section className="mt-20" aria-labelledby="modes-heading">
          <h2 id="modes-heading" className="text-sm font-medium uppercase tracking-[0.15em] text-neutral-400">
            Visual modes
          </h2>
          <ul className="mt-6 grid gap-px overflow-hidden rounded-xl border border-neutral-800 bg-neutral-800 sm:grid-cols-2">
            {MODES.map((mode) => (
              <li key={mode.name} className="bg-neutral-950 p-5">
                <p className="font-medium">{mode.name}</p>
                <p className="mt-1 text-sm text-neutral-400">{mode.desc}</p>
              </li>
            ))}
          </ul>
        </section>

        <section className="mt-16" aria-labelledby="limits-heading">
          <h2 id="limits-heading" className="text-sm font-medium uppercase tracking-[0.15em] text-neutral-400">
            How the audio works
          </h2>
          <p className="mt-4 leading-relaxed text-neutral-300">
            Browsers do not let websites read Spotify&apos;s audio. To make the visuals follow the
            actual sound, share the tab&apos;s audio when the player asks (Chrome and Edge support
            this). Without it, the visuals run on a tempo-based animation and the player marks
            them as simulated.
          </p>
        </section>
      </div>
    </main>
  );
}

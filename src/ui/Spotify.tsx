import { useEffect, useRef, useState } from 'react';
import type { Shelf, Track } from '../spotify/types';
import { closeHearing, elsewhere, hearing, here, playSpotify, say, spotify, useStudio, type Pick } from '../studio';
import { Icon } from './icons';
import { clock } from './Line';

const SAVED: Shelf = { id: 'saved', kind: 'saved', title: 'Liked Songs', by: '', art: '', uri: '', url: 'https://open.spotify.com/collection/tracks', count: 0 };
const small = (track: Track) => [...track.artwork].sort((a, b) => a.width - b.width)[0]?.url ?? '';

function Song({ track, pick }: { track: Track; pick(): Pick }) {
  const on = spotify.track?.uri === track.uri;
  return (
    <li className="song" data-on={on || undefined}>
      <button type="button" className="song-main" onClick={() => void (on ? spotify.toggle() : playSpotify(pick()))}>
        <span className="song-art plain" aria-hidden="true">{small(track) && <img src={small(track)} alt="" loading="lazy" />}</span>
        <span className="song-words"><strong dir="auto">{track.title}</strong><span dir="auto">{track.artists.join(', ')}</span></span>
        <span className="song-time">{clock(track.duration)}</span>
      </button>
      <button type="button" className="round quiet small" aria-label={`Play ${track.title} next`} title="Play next" onClick={() => void spotify.add(track.uri).then(() => { if (!spotify.problem) say(`“${track.title}” plays next.`); })}><Icon name="add" /></button>
    </li>
  );
}

function Cover({ shelf, open }: { shelf: Shelf; open(): void }) {
  return (
    <button type="button" className="shelf" onClick={open}>
      <span className="shelf-art" aria-hidden="true">{shelf.art ? <img src={shelf.art} alt="" loading="lazy" /> : shelf.kind === 'saved' ? <Icon name="heart" /> : <Icon name="queue" />}</span>
      <strong dir="auto">{shelf.title}</strong>
      <span dir="auto">{shelf.kind === 'saved' ? 'Everything you’ve liked' : shelf.kind === 'album' ? shelf.by : shelf.count ? `${shelf.count} songs` : shelf.by}</span>
    </button>
  );
}

// One playlist, album or the liked songs.
function Songs({ shelf, back }: { shelf: Shelf; back(): void }) {
  const [songs, setSongs] = useState<Track[]>([]);
  const [next, setNext] = useState<number | null>(0);
  const [state, setState] = useState<'' | 'busy' | 'closed'>('');
  const more = async (from: number) => {
    setState('busy');
    const page = await spotify.songs(shelf, from);
    if (!page) { setState('closed'); return; }
    setSongs(before => (from ? [...before, ...page.items] : page.items));
    setNext(page.next);
    setState('');
  };
  useEffect(() => { void more(0); }, []);
  // The liked songs have no address Spotify can play from, so they are sent as a list.
  const pick = (first?: Track): Pick => (shelf.uri ? { context: shelf.uri, first: first?.uri } : { songs: songs.slice(first ? songs.indexOf(first) : 0).map(({ uri }) => uri) });
  return (
    <>
      <div className="shelf-head">
        <button type="button" className="round quiet" aria-label="Back to all music" onClick={back}><Icon name="left" /></button>
        <div><h3 dir="auto">{shelf.title}</h3>{shelf.by && <span dir="auto">{shelf.by}</span>}</div>
        {songs.length > 0 && <button type="button" className="play small lit" aria-label={`Play ${shelf.title}`} onClick={() => void playSpotify(pick())}><Icon name="play" /></button>}
      </div>
      <ol className="queue">{songs.map((track, i) => <Song key={`${track.uri}-${i}`} track={track} pick={() => pick(track)} />)}</ol>
      {state === 'busy' && <p className="fine" role="status">Getting the songs</p>}
      {state === 'closed' && <p className="fine">Spotify won’t list these songs here. {shelf.uri && <button type="button" className="link" onClick={() => void playSpotify({ context: shelf.uri })}>Play it anyway</button>}</p>}
      {!state && !songs.length && <p className="fine">There is nothing in here that can be played.</p>}
      {!state && next !== null && songs.length > 0 && <button type="button" className="chip lit" onClick={() => void more(next)}>Show more</button>}
    </>
  );
}

const TROUBLE: Record<string, string> = {
  premium: 'Spotify only plays here for Premium accounts.', unsupported: 'This browser can’t run Spotify’s player. Use Chrome or Edge on a computer.',
  login: 'Spotify didn’t accept this login. Disconnect below, then log in again.', offline: 'Spotify’s player didn’t answer. Your music still shows; try a song to call it again.',
  'not-invited': 'This Spotify account isn’t on the guest list. Whoever runs this Waveline can add it by its email address.', busy: 'Spotify asked Waveline to slow down. It carries on in a moment.', quota: 'Spotify has had enough requests for today. Try again later.',
};

export function Spotify() {
  useStudio();
  const [shelves, setShelves] = useState<Shelf[] | null>(null);
  const [next, setNext] = useState<number | null>(null);
  const [open, setOpen] = useState<Shelf | null>(null);
  const [words, setWords] = useState('');
  const [found, setFound] = useState<{ songs: Track[]; shelves: Shelf[] } | null>(null);
  const [looking, setLooking] = useState(false);
  const more = async (from = 0) => {
    const page = await spotify.shelves(from);
    setShelves(before => [...(from ? before ?? [] : []), ...(page?.items ?? [])]);
    setNext(page?.next ?? null);
  };
  useEffect(() => { void more(); }, []);
  // Waits for a pause in the typing: Spotify counts every question.
  useEffect(() => {
    const text = words.trim();
    if (text.length < 2) { setFound(null); setLooking(false); return; }
    setLooking(true);
    let gone = false;
    const timer = setTimeout(() => void spotify.search(text).then(result => { if (!gone) { setFound(result ?? { songs: [], shelves: [] }); setLooking(false); } }), 380);
    return () => { gone = true; clearTimeout(timer); };
  }, [words]);
  const away = elsewhere();
  const trouble = TROUBLE[here.problem] ?? TROUBLE[spotify.problem];
  if (open) return <><h2 className="sr">Spotify</h2><Songs key={open.uri || open.id} shelf={open} back={() => setOpen(null)} /></>;
  return (
    <>
      <h2 className="with-logo"><Icon name="spotify" />Spotify</h2>
      <form className="field" role="search" onSubmit={event => event.preventDefault()}>
        <input type="search" value={words} onChange={event => setWords(event.target.value)} placeholder="Songs, albums, playlists" aria-label="Search Spotify" autoFocus={matchMedia('(min-width: 761px)').matches} autoComplete="off" spellCheck={false} />
      </form>
      {trouble && <p className="trouble" role="alert">{trouble}</p>}
      {away && !words && (
        <button type="button" className="away lit" onClick={() => void playSpotify({ move: true })}>
          <span className="song-art plain" aria-hidden="true">{small(away.track) && <img src={small(away.track)} alt="" />}</span>
          <span className="song-words"><strong dir="auto">Move “{away.track.title}” here</strong><span>Playing on {away.device}</span></span>
        </button>
      )}
      {found ? (
        <>
          {found.songs.length > 0 && <ol className="queue">{found.songs.map((track, i) => <Song key={track.uri} track={track} pick={() => ({ songs: found.songs.slice(i).map(({ uri }) => uri) })} />)}</ol>}
          {found.shelves.length > 0 && <div className="shelves">{found.shelves.map(shelf => <Cover key={shelf.uri} shelf={shelf} open={() => setOpen(shelf)} />)}</div>}
          {!looking && !found.songs.length && !found.shelves.length && <p className="fine">Nothing on Spotify is called “{words.trim()}”.</p>}
        </>
      ) : looking ? <p className="fine" role="status">Looking</p> : (
        <>
          <div className="shelves">
            <Cover shelf={SAVED} open={() => setOpen(SAVED)} />
            {shelves?.map(shelf => <Cover key={shelf.uri} shelf={shelf} open={() => setOpen(shelf)} />)}
          </div>
          {next !== null && <button type="button" className="chip lit" onClick={() => void more(next)}>Show more</button>}
          <button type="button" className="link quiet-link" onClick={() => spotify.signOut()}>Disconnect Spotify</button>
        </>
      )}
    </>
  );
}

// The browser is about to ask something that sounds stranger than it is.
export function Hearing() {
  useStudio();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (hearing.open && !dialog.current?.open) dialog.current?.showModal();
    if (!hearing.open) dialog.current?.close();
  }, [hearing.open]);
  return (
    <dialog ref={dialog} className="guide" aria-labelledby="hearing-title" onClose={() => { if (hearing.open) closeHearing(); }} onClick={event => { if (event.target === dialog.current) closeHearing(); }}>
      {hearing.open && (
        <div className="guide-inner">
          <button className="round quiet close" type="button" aria-label="Close" onClick={closeHearing}><Icon name="close" /></button>
          <h2 id="hearing-title">Let Waveline hear it</h2>
          <p>Spotify plays right here, but it keeps the sound to itself. Your browser will ask to <strong>share this tab</strong>. That’s only so Waveline can listen: nothing is recorded and nothing leaves this computer.</p>
          <p className="sample" aria-hidden="true"><Icon name="loud" /> Also share tab audio <i /></p>
          <button className="big lit" type="button" autoFocus onClick={() => { const { pick } = hearing; if (pick) void playSpotify(pick, true); }}>Share this tab and play</button>
        </div>
      )}
    </dialog>
  );
}

import { useState } from 'react';
import { Reorder } from 'motion/react';
import type { Track } from '@core/library.js';
import { askForTab, inApp, listenToComputer, audio, canShareTab, DEMOS, playingHere, library, listenToMic, on, openConnect, openFiles, player, playDemo, say, show, source, spotify, spotifyReady, upNext, useStudio, type Item } from '../studio';
import { Icon } from './icons';
import { clock } from './Line';

function Row({ item, lit }: { item: Item; lit?: boolean }) {
  return (
    <li className="song" data-on={lit || undefined}>
      <a className="song-main" href={item.url} target="_blank" rel="noopener noreferrer">
        <span className="song-art" aria-hidden="true">{item.art && <img src={item.art} alt="" />}</span>
        <span className="song-words"><strong dir="auto">{item.title}</strong><span dir="auto">{item.artist}</span></span>
        <span className="song-time">{clock(item.seconds)}</span>
      </a>
    </li>
  );
}

function AddLink() {
  const [text, setText] = useState('');
  return (
    <form className="field" onSubmit={async event => {
      event.preventDefault();
      const link = /(?:open\.spotify\.com\/(?:intl-[\w-]+\/)?|spotify:)(track|episode)[/:]([A-Za-z0-9]{22})/.exec(text);
      if (!link) { say('Paste the link of one song. In Spotify: Share, then Copy song link.', { kind: 'problem' }); return; }
      await spotify.add(`spotify:${link[1]}:${link[2]}`);
      if (!spotify.problem) { setText(''); say('Added. It plays next.'); }
    }}>
      <input value={text} onChange={event => setText(event.target.value)} placeholder="Paste a Spotify song link" aria-label="Spotify song link" />
      <button className="chip lit" type="submit">Add</button>
    </form>
  );
}

const TROUBLE: Record<string, string> = {
  premium: 'Spotify only lets Premium accounts be controlled from here. The song and the queue still show.',
  offline: 'Spotify cannot be reached right now. Waveline keeps trying.', busy: 'Spotify asked Waveline to slow down. It carries on in a moment.',
  quota: 'This Spotify app has used up its share for now. Try again later.', 'signed-out': 'Spotify ended this login. Log in again.',
};

function FromSpotify() {
  const now = on();
  const mine = now?.kind === 'spotify';
  const track = spotify.track;
  const next = upNext();
  return (
    <section className="part">
      <h3><Icon name="spotify" />Spotify{spotify.device && <small>on {spotify.device.name}</small>}</h3>
      {spotify.problem && TROUBLE[spotify.problem] && <p className="fine">{TROUBLE[spotify.problem]}</p>}
      {track ? (
        <>
          <ol className="queue">{<Row item={{ id: track.id, title: track.title, artist: track.artists.join(', '), art: track.artwork.at(-1)?.url ?? '', url: track.url, seconds: track.duration }} lit />}</ol>
          {!mine && !playingHere() && canShareTab && <button className="chip lit" type="button" onClick={askForTab}><Icon name="tab" />Share its tab to see it</button>}
          <h4>Next</h4>
          {next.length ? <ol className="queue">{next.map((item, i) => <Row key={`${item.id}-${i}`} item={item} />)}</ol> : <p className="fine">Spotify has nothing lined up after this.</p>}
          <AddLink />
          <div className="row">
            {spotify.can.shuffle && <button className="chip lit" type="button" aria-pressed={spotify.shuffle} onClick={() => void spotify.setShuffle(!spotify.shuffle)}><Icon name="shuffle" />Shuffle</button>}
            {spotify.can.repeat && <button className="chip lit" type="button" aria-pressed={spotify.repeat !== 'off'} onClick={() => void spotify.setRepeat(({ off: 'context', context: 'track', track: 'off' } as const)[spotify.repeat])}><Icon name="repeat" />{{ off: 'Repeat', context: 'Repeat all', track: 'Repeat one' }[spotify.repeat]}</button>}
            <button className="chip lit" type="button" onClick={() => spotify.signOut()}>Disconnect</button>
          </div>
        </>
      ) : (
        <>
          <p className="fine">Nothing is playing in Spotify yet.</p>
          <div className="row">{canShareTab && <button className="chip lit" type="button" onClick={() => show('spotify')}><Icon name="spotify" />Choose something</button>}<button className="chip lit" type="button" onClick={() => spotify.signOut()}>Disconnect</button></div>
        </>
      )}
    </section>
  );
}

export function Queue() {
  useStudio();
  const now = on();
  const connected = spotify.status === 'on';
  return (
    <>
      <h2>Queue</h2>
      {connected && <FromSpotify />}
      {!connected && now && now.kind !== 'song' && (
        <section className="part">
          <h3>{{ tab: 'From the shared tab', computer: 'From this computer', mic: 'From the microphone', spotify: '' }[now.kind]}</h3>
          <p className="fine">{now.kind === 'mic' ? 'Waveline hears the room, so it cannot know the song or what comes next.' : now.item ? `“${now.item.title}” is playing. What comes next stays in the app that plays it.` : `Waveline hears the sound but ${inApp ? 'nothing says' : 'the browser does not say'} which song it is or what comes next.`}{now.kind !== 'mic' && spotifyReady() && ' If it is Spotify, log in and both show up here.'}</p>
          {now.kind !== 'mic' && spotifyReady() && <button className="chip lit" type="button" onClick={openConnect}><Icon name="spotify" />Log in with Spotify</button>}
        </section>
      )}
      <Yours heading={connected || (now !== null && now.kind !== 'song')} invite={spotifyReady() && !connected && (!now || now.kind === 'song')} />
    </>
  );
}

function Yours({ heading, invite }: { heading: boolean; invite: boolean }) {
  const { tracks, current, shuffle, repeat, upcoming } = library;
  const playing = source() === 'song';
  const now = on();
  const missing = DEMOS.some(({ id }) => !tracks.some(track => track.demo === id));
  const remove = (track: Track) => {
    library.remove(track.id);
    say(`Removed ${track.title}.`, { action: { label: 'Undo', run: () => library.restore() } });
  };
  // Shuffled songs are listed in the order they will play, so the list never says one thing and does another.
  const rows = shuffle && current ? [current, ...upcoming, ...tracks.filter(track => track !== current && !upcoming.includes(track))] : [...tracks];
  const next = playing ? (repeat === 'one' ? current : upcoming[0]) : null;
  return (
    <section className="part">
      {heading && <h3>Your songs</h3>}
      <div className="row">
        <button className="chip lit" type="button" onClick={() => openFiles(false)}><Icon name="add" />Add songs</button>
        {canShareTab && <button className="chip lit" type="button" onClick={askForTab}><Icon name="tab" />Listen to a tab</button>}
        {inApp && now?.kind !== 'computer' && <button className="chip lit" type="button" onClick={() => void listenToComputer()}><Icon name="loud" />Listen to this computer</button>}
        <button className="chip lit" type="button" onClick={() => void listenToMic()}><Icon name="mic" />Microphone</button>
        {invite && <button className="chip lit" type="button" onClick={openConnect}><Icon name="spotify" />Log in with Spotify</button>}
      </div>
      <Reorder.Group axis="y" as="ol" className="queue" values={rows} onReorder={order => {
        if (shuffle) return;
        const moved = order.findIndex((track, i) => track !== tracks[i]);
        if (moved < 0) return;
        // Dragging swaps neighbours, so one of the two at the first difference has moved.
        library.move(order[moved].id, moved);
      }}>
        {rows.map((track, i) => (
          <Reorder.Item key={track.id} value={track} className="song" dragListener={!shuffle} data-on={(playing && track === current) || undefined} data-past={(playing && track !== current && !upcoming.includes(track)) || undefined}>
            <button type="button" className="song-main" onClick={() => {
              if (track.demo && track !== current) playDemo(track.demo);
              else if (track !== current) library.select(track.id);
              else if (audio.playing) player.pause();
              else void player.play();
            }} onKeyDown={event => {
              const by = event.altKey && { ArrowUp: -1, ArrowDown: 1 }[event.key];
              if (by && !shuffle) { event.preventDefault(); library.move(track.id, i + by); }
              if (event.key === 'Delete') remove(track);
            }}>
              <span className="song-art" aria-hidden="true">{track.artwork ? <img src={track.artwork} alt="" /> : <Icon name={track === current && audio.playing ? 'pause' : 'play'} />}</span>
              <span className="song-words"><strong dir="auto">{track.title}</strong><span dir="auto">{track.artist || 'Unknown artist'}</span></span>
              <span className="song-time">{track === next ? 'Next' : track.duration ? clock(track.duration) : ''}</span>
            </button>
            <button type="button" className="round quiet small" aria-label={`Remove ${track.title}`} onClick={() => remove(track)}><Icon name="close" /></button>
          </Reorder.Item>
        ))}
      </Reorder.Group>
      {!tracks.length && <p className="empty">Drop songs or folders anywhere on the page, or add them here.</p>}
      <div className="row">
        <button className="chip lit" type="button" aria-pressed={shuffle} onClick={() => { library.shuffle = !shuffle; }}><Icon name="shuffle" />Shuffle</button>
        <button className="chip lit" type="button" aria-pressed={repeat !== 'off'} onClick={() => { library.repeat = ({ off: 'all', all: 'one', one: 'off' } as const)[repeat]; }}><Icon name="repeat" />{{ off: 'Repeat', all: 'Repeat all', one: 'Repeat one' }[repeat]}</button>
        {missing && <button className="chip lit" type="button" onClick={() => DEMOS.forEach(({ id }) => library.addDemo(id))}>Bring back the demos</button>}
      </div>
      <p className="fine">Songs you add stay on this device and come back next time.</p>
    </section>
  );
}

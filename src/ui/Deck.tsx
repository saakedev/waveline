import { useEffect, useRef } from 'react';
import { motion } from 'motion/react';
import { canClip, toggleClip, useClip } from '../clip';
import { audio, canShareTab, enterTv, hear, leave, listenToTab, on, openConnect, panel, player, playingHere, show, silent, spotify, spotifyReady, toggleFull, useStudio } from '../studio';
import { Icon } from './icons';
import { clock, Line } from './Line';

function Clock() {
  const text = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const tick = () => { const now = on(); if (text.current && now) text.current.textContent = `${clock(now.position())} / ${clock(now.item?.seconds ?? 0)}`; };
    tick();
    const timer = window.setInterval(tick, 250);
    return () => clearInterval(timer);
  }, []);
  return <span className="clock" ref={text} aria-hidden="true" />;
}

const ELSEWHERE = { song: '', spotify: 'Volume is set in Spotify', tab: 'Volume is set in that tab', computer: 'Volume is set on this computer', mic: 'Volume is set on your speakers' };
export function Volume() {
  const now = on();
  const before = useRef(.7);
  if (!now) return null;
  // No slider that does nothing: when nobody here can set the loudness, say who can.
  if (!now.volume) return <span className="volume-note">{ELSEWHERE[now.kind]}</span>;
  const { value, set } = now.volume;
  return (
    <div className="volume">
      <button className="round quiet" type="button" aria-label={value ? 'Mute' : 'Sound on'} onClick={() => { if (value) { before.current = value; set(0); } else set(before.current); }}><Icon name={value ? 'loud' : 'mute'} /></button>
      <input type="range" min={0} max={1} step={.01} value={value} aria-label="Volume" style={{ '--fill': value } as React.CSSProperties} onChange={event => set(Number(event.target.value))} />
    </div>
  );
}

const NAMES = { song: '', spotify: 'Spotify', tab: 'Listening to a tab', computer: 'Listening to this computer', mic: 'Listening to the microphone' };
export function Deck() {
  useStudio();
  const left = useClip();
  const now = on();
  if (!now) return null;
  const { kind, item } = now;
  const live = kind !== 'song';
  const tempo = player.tempo ?? audio.tempo;
  return (
    <motion.footer className="deck" initial={{ opacity: 0, y: 36 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: 36 }} transition={{ duration: .6, ease: [.2, .8, .2, 1] }}>
      <Line />
      <div className="deck-row">
        <div className="now">
          {item?.art && <img src={item.art} alt="" width={52} height={52} />}
          <div className="now-words">
            {item?.url ? <a href={item.url} target="_blank" rel="noopener noreferrer"><strong dir="auto">{item.title}</strong></a> : <strong dir="auto">{item?.title ?? NAMES[kind]}</strong>}
            {item
              ? <span><span dir="auto" role="status">{player.loading && !live && !audio.playing ? 'Opening' : item.artist || 'Unknown artist'}</span>{item.seconds > 0 && <Clock />}{kind === 'spotify' && <Icon name="spotify" />}</span>
              : <span><span role="status">{silent > 3 ? (kind === 'computer' ? 'Nothing is playing yet. Press play anywhere and it lights up.' : 'Nothing is playing there yet. Press play and it lights up.') : 'Live'}</span>
                {spotifyReady() && kind === 'tab' && silent <= 3 && spotify.status !== 'on' && <button className="link" type="button" onClick={openConnect}>Is it Spotify? Show the song</button>}</span>}
          </div>
        </div>
        <div className="transport">
          {now.previous && <button className="round quiet" type="button" aria-label="Previous song" onClick={now.previous}><Icon name="back" /></button>}
          {now.toggle
            ? <button className="play lit" type="button" aria-label={now.playing ? 'Pause' : 'Play'} onClick={now.toggle}><Icon name={now.playing ? 'pause' : 'play'} /></button>
            : live && kind !== 'spotify' && <button className="play lit" type="button" aria-label="Stop listening" title="Stop listening (Space)" onClick={leave}><Icon name="stop" /></button>}
          {now.next && <button className="round quiet" type="button" aria-label="Next song" onClick={now.next}><Icon name="next" /></button>}
          {kind === 'tab' && <button className="round quiet" type="button" aria-label="Choose another tab" title="Choose another tab" onClick={() => { leave(); void listenToTab(); }}><Icon name="tab" /></button>}
          {kind === 'spotify' && playingHere() && !audio.input && <button className="chip lit" type="button" onClick={() => void hear()}>Let Waveline hear it</button>}
          {(kind === 'spotify' || (kind === 'computer' && now.toggle)) && <button className="round quiet" type="button" aria-label="Stop listening" title={kind === 'computer' ? 'Stop listening to this computer' : playingHere() ? 'Stop and go back to the start' : 'Stop listening to this tab'} onClick={leave}><Icon name="close" /></button>}
        </div>
        <div className="tools">
          {tempo && <span className="tempo"><i aria-hidden="true" />{Math.round(tempo.bpm)} BPM</span>}
          <Volume />
          <button className="tool lit" type="button" aria-expanded={panel === 'look'} onClick={() => show('look')}><Icon name="look" /><span>Scenes</span></button>
          {canShareTab && spotifyReady() && spotify.status === 'on' && <button className="round quiet" type="button" aria-label="Spotify" title="Your Spotify music" aria-expanded={panel === 'spotify'} onClick={() => show('spotify')}><Icon name="spotify" /></button>}
          <button className="tool lit" type="button" aria-expanded={panel === 'queue'} onClick={() => show('queue')}><Icon name="queue" /><span>Queue</span></button>
          <button className="tool lit" type="button" title="TV mode (M)" onClick={enterTv}><Icon name="tv" /><span>TV</span></button>
          {canClip && !playingHere() && <button className="tool lit" type="button" aria-pressed={left > 0} onClick={() => void toggleClip()}><Icon name="clip" /><span>{left ? `${left} s left` : 'Clip'}</span></button>}
          <button className="round quiet" type="button" aria-label="Full screen" title="Full screen (F)" onClick={() => void toggleFull()}><Icon name="full" /></button>
        </div>
      </div>
    </motion.footer>
  );
}

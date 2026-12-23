import { useEffect, useRef, useState } from 'react';
import { css } from '../stage/lights';
import { choose, endTrip, engine, enterTv, light, lights, otherScreen, SCENES, setStrobe, settings, SKINS, skin, startTrip, strobe, TEXTURES, TRAILS, trip, tv, useStudio, waiting, wear } from '../studio';
import { TRIPS } from '../tv/trip';
import { Icon } from './icons';

const TABS = ['Scenes', 'Skins', 'Mix', 'TV'] as const;
let last: (typeof TABS)[number] = 'Scenes';

export function Look() {
  useStudio();
  const [tab, setTab] = useState(last);
  const go = (next: typeof last) => { last = next; setTab(next); };
  return (
    <>
      <div className="tabs" role="tablist" aria-label="What to change">
        {TABS.map(name => (
          <button key={name} type="button" role="tab" id={`tab-${name}`} aria-selected={tab === name} aria-controls="look" tabIndex={tab === name ? 0 : -1} onClick={() => go(name)}
            onKeyDown={event => {
              const by = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
              if (!by) return;
              event.preventDefault();
              const next = TABS[(TABS.indexOf(name) + by + TABS.length) % TABS.length];
              go(next);
              document.getElementById(`tab-${next}`)?.focus();
            }}>{name}</button>
        ))}
      </div>
      <div className="look" role="tabpanel" id="look" aria-labelledby={`tab-${tab}`}>
        {tab === 'Scenes' ? <Scenes /> : tab === 'Skins' ? <Skins /> : tab === 'Mix' ? <Mix /> : <Dark />}
      </div>
      <Pilot />
    </>
  );
}

function Scenes() {
  return (
    <div className="scenes" role="group" aria-label="Scenes">
      {SCENES.map(({ id, name }, i) => (
        <button key={id} type="button" className="scene lit" aria-pressed={settings.scene === id} aria-busy={waiting === id} onPointerEnter={() => engine?.prepare(id)} onFocus={() => engine?.prepare(id)} onClick={() => choose('scene', id)}>
          <img src={`./scenes/${id}.webp`} alt="" width={320} height={180} loading={i < 8 ? 'eager' : 'lazy'} />
          <span>{name}{i < 9 && <kbd aria-hidden="true">{i + 1}</kbd>}</span>
        </button>
      ))}
    </div>
  );
}

function Skins() {
  const worn = skin();
  return (
    <div className="scenes" role="group" aria-label="Skins">
      {SKINS.map(item => (
        <button key={item.id} type="button" className="scene lit" aria-pressed={worn === item} onClick={() => wear(item)}>
          <img src={`./skins/${item.id}.webp`} alt="" width={320} height={180} loading="lazy" />
          <span>{item.name}</span>
        </button>
      ))}
    </div>
  );
}

function Mix() {
  return (
    <>
      <h3 id="light">Light</h3>
      <div className="lights" role="group" aria-labelledby="light">
        {lights().map(item => (
          <button key={item.id} type="button" className="light" aria-pressed={light() === item} onClick={() => choose('light', item.id)}>
            <i style={{ background: `linear-gradient(90deg in oklab, ${item.stops.map(css).join(', ')})` }} />
            {item.name}
          </button>
        ))}
      </div>
      <h3 id="trail">Trails</h3>
      <div className="row" role="group" aria-labelledby="trail">
        {TRAILS.map(({ id, name }) => <button key={id} type="button" className="chip lit" aria-pressed={settings.trail === id} onClick={() => choose('trail', id)}>{name}</button>)}
      </div>
      <h3 id="texture">Texture</h3>
      <div className="row" role="group" aria-labelledby="texture">
        {TEXTURES.map(({ id, name }) => <button key={id} type="button" className="chip lit" aria-pressed={settings.texture === id} onClick={() => choose('texture', id)}>{name}</button>)}
      </div>
      <label className="slider"><span>Strength</span>
        <input type="range" min={0} max={1} step={.01} value={settings.intensity} style={{ '--fill': settings.intensity } as React.CSSProperties} onChange={event => choose('intensity', Number(event.target.value))} />
      </label>
      <button className="chip lit" type="button" aria-pressed={settings.held} onClick={() => choose('held', !settings.held)}>{settings.held ? 'Let it move' : 'Hold still'}</button>
      <Strobe />
    </>
  );
}

function Strobe() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [asking, setAsking] = useState(false);
  useEffect(() => { if (asking) dialog.current?.showModal(); }, [asking]);
  return (
    <div className="strobe">
      <button className="chip lit" type="button" aria-pressed={strobe} onClick={() => (strobe ? setStrobe(false) : setAsking(true))}>{strobe ? 'Strobe is on' : 'Strobe'}</button>
      <p className="fine">Off unless you switch it on, every visit. Hard flashing can cause seizures.</p>
      {asking && (
        <dialog ref={dialog} className="guide" aria-labelledby="strobe-title" onClose={() => setAsking(false)}>
          <div className="guide-inner">
            <h2 id="strobe-title">Hard flashing ahead</h2>
            <p>With the strobe on, the whole screen blinks about nine times a second when the music is at its loudest. That can cause seizures in people with photosensitive epilepsy, including people who have never had one.</p>
            <p>Ask everyone in the room first. Keep a lamp on and sit back from the screen. If anyone feels strange, look away and switch it off.</p>
            <div className="row">
              <button className="big lit" type="button" autoFocus onClick={() => dialog.current?.close()}>Keep it off</button>
              <button className="chip lit" type="button" onClick={() => { setStrobe(true); dialog.current?.close(); }}>Everyone is fine with it, switch it on</button>
            </div>
          </div>
        </dialog>
      )}
    </div>
  );
}

// What changes by itself, whichever of these is open.
function Pilot() {
  return (
    <div className="pilot">
      <span id="auto">Change by itself</span>
      <div className="seg" role="group" aria-labelledby="auto">
        {([['', 'Off'], ['slow', 'Slow'], ['normal', 'Steady'], ['quick', 'Quick']] as const).map(([pace, name]) => (
          <button key={name} type="button" aria-pressed={settings.auto === pace} onClick={() => choose('auto', pace)}>{name}</button>
        ))}
      </div>
    </div>
  );
}

// The lights go out: everything for a television and a dark room.
function Dark() {
  return (
    <div className="dark">
      <section>
        <h3>TV mode</h3>
        <p>Only the picture, over the whole screen. Scenes and skins change with the music.</p>
        <div className="row">
          <button className="chip lit" type="button" onClick={enterTv}><Icon name="tv" />Start TV mode</button>
          <button className="chip lit" type="button" aria-pressed={Boolean(tv.screen)} onClick={() => void otherScreen()}><Icon name="out" />{tv.screen ? 'Close the other window' : 'Show on another screen'}</button>
        </div>
      </section>
      <section>
        <h3 id="trip">Take a trip</h3>
        <p>TV mode with a beginning and an end. It starts so gently you won’t notice, goes a long way out and brings you back.</p>
        <div className="row" role="group" aria-labelledby="trip">
          {trip
            ? <button className="chip lit" type="button" onClick={endTrip}>End it now, {trip.left} min left</button>
            : TRIPS.map(minutes => <button key={minutes} className="chip lit" type="button" onClick={() => startTrip(minutes)}>{minutes} minutes</button>)}
        </div>
      </section>
      <section>
        <h3 id="company">Someone in the dark</h3>
        <p>In TV mode, or on another screen, somebody may be standing in the picture.</p>
        <div className="row" role="group" aria-labelledby="company">
          {([[true, 'Let them in'], [false, 'Keep them out']] as const).map(([to, name]) => <button key={name} className="chip lit" type="button" aria-pressed={settings.company === to} onClick={() => choose('company', to)}>{name}</button>)}
        </div>
      </section>
    </div>
  );
}

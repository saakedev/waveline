(() => {
  'use strict';

  const root = document.getElementById('spotify-player');
  if (!root || root.dataset.spotifyMounted) return;
  root.dataset.spotifyMounted = 'true';

  const open = 'https://open.spotify.com';
  const accounts = 'https://accounts.spotify.com';
  const playerApi = 'https://api.spotify.com/v1/me/player';
  const pendingKey = 'waveline.spotify.pkce';
  const scopes = 'user-read-playback-state user-modify-playback-state';
  const clientPattern = /^[a-f0-9]{32}$/i;
  const callbackPath = /^\/lab\/waveline(?:[/-]|$)/.test(location.pathname) ||
    /^(?:www\.)?saake\.dev$/.test(location.hostname) ? '/lab/waveline/' : '/';
  const redirectUri = location.origin + callbackPath;
  const configuredId = root.dataset.spotifyClientId?.trim() || '';
  const publicId = clientPattern.test(configuredId) ? configuredId : '';

  root.innerHTML = `
    <div class="spotify-intro">
      <h2>Spotify</h2>
      <p class="spotify-selection"><strong id="spotify-selection"></strong> <a id="spotify-open" target="_blank" rel="noopener noreferrer">Open in Spotify</a></p>
      <p class="spotify-note">Listen here with Spotify’s own player. Browsers keep its audio private, so visuals, tempo and covers use Demo, File or Mic.</p>
    </div>
    <div class="spotify-player-area">
      <div id="spotify-embed" class="spotify-embed" hidden></div>
      <p id="spotify-load-status" class="spotify-note" role="status" tabindex="-1">Loading Spotify player…</p>
      <button id="spotify-switch" class="quiet spotify-switch" type="button" aria-controls="spotify-embed" hidden>Switch to Spotify</button>
    </div>
    <form class="spotify-row" id="spotify-link-form">
      <label class="sr-only" for="spotify-link">Spotify link</label>
      <input id="spotify-link" type="text" inputmode="url" autocomplete="off" spellcheck="false" maxlength="2048" placeholder="Paste a Spotify link">
      <button type="submit" class="quiet">Load Spotify link</button>
    </form>
    <p id="spotify-embed-status" class="spotify-note" role="status"></p>
    <div id="spotify-session">
      <details id="spotify-advanced" class="spotify-advanced">
        <summary>Advanced: remote control</summary>
        <p class="spotify-note">Optional. See and control what plays on your own Spotify devices. Needs Spotify Premium and an active device.</p>
        <div id="spotify-setup">
          <p class="spotify-note">This uses a Spotify developer app you register. Add this redirect URI exactly in your Spotify Developer Dashboard:</p>
          <code id="spotify-callback"></code>
          <label for="spotify-client-id">Spotify client ID</label>
          <input id="spotify-client-id" type="text" autocomplete="off" spellcheck="false" maxlength="32">
          <p class="spotify-note">Use your app’s public client ID. In Development Mode the app owner needs Premium and your account must be on the app’s allowlist.</p>
        </div>
        <div class="spotify-row">
          <button id="spotify-connect" type="button" class="quiet" hidden>Connect Spotify</button>
          <button id="spotify-refresh" type="button" class="quiet" hidden>Refresh Spotify</button>
          <button id="spotify-disconnect" type="button" class="quiet" hidden>Disconnect Spotify</button>
        </div>
      </details>
      <div id="spotify-now" hidden>
        <img id="spotify-art" width="64" height="64" alt="" referrerpolicy="no-referrer" hidden>
        <div>
          <a id="spotify-track" target="_blank" rel="noopener noreferrer"></a>
          <p id="spotify-artist" class="spotify-note"></p>
          <p id="spotify-device" class="spotify-note"></p>
        </div>
      </div>
      <div id="spotify-controls" class="spotify-row" hidden>
        <button id="spotify-prev" type="button" class="quiet">Previous track</button>
        <button id="spotify-toggle" type="button" class="quiet">Play Spotify</button>
        <button id="spotify-next" type="button" class="quiet">Next track</button>
        <label class="spotify-volume">Volume
          <input id="spotify-volume" aria-label="Spotify device volume" type="range" min="0" max="100" value="0">
        </label>
      </div>
      <p id="spotify-status" class="spotify-note" role="status"></p>
    </div>`;

  const $ = id => root.querySelector('#spotify-' + id);
  const link = $('link');
  const embed = $('embed');
  const loadStatus = $('load-status');
  const embedStatus = $('embed-status');
  const switchButton = $('switch');
  const connect = $('connect');
  const client = $('client-id');
  const setup = $('setup');
  const advanced = $('advanced');
  // A site-configured app needs no developer setup, so its controls show without the disclosure.
  if (publicId) {
    advanced.open = true;
    advanced.dataset.public = '';
  }
  const status = $('status');
  const track = $('track');
  const art = $('art');
  const volume = $('volume');
  const toggle = $('toggle');

  const updateConnectButton = () => {
    connect.hidden = Boolean(session) || !clientPattern.test(client.value.trim());
    connect.disabled = signingIn;
    connect.textContent = signingIn ? 'Connecting to Spotify…' : 'Connect Spotify';
  };

  function parseLink(value) {
    try {
      const url = new URL(value.trim());
      if (url.origin !== open || url.username || url.password) return null;
      const content = url.pathname.match(/^\/(?:intl-[a-z]{2}(?:-[a-z]{2})?\/)?(?:embed\/)?(track|album|playlist)\/([a-z0-9]{22})\/?$/i);
      if (content) return { type: content[1].toLowerCase(), id: content[2] };
    } catch {
      // Only full Spotify URLs are accepted.
    }
    return null;
  }

  const contentUrl = ({ type, id }) => open + '/' + type + '/' + id;
  const emitPlay = source => root.dispatchEvent(new CustomEvent('waveline:spotify-play', {
    bubbles: true, detail: { source }
  }));
  const defaultTrack = { type: 'track', id: '4cOdK2wGLETKBW3PvgPWqT' };
  let entity = defaultTrack;
  let api;
  let embedController;
  let embedFallback = false;
  let embedGeneration = 0;
  let embedPlaying = false;
  let frameTimeout;
  let localSelected = false;

  function showSelection() {
    $('open').href = contentUrl(entity);
    $('selection').textContent = entity.type === defaultTrack.type && entity.id === defaultTrack.id
      ? 'Never Gonna Give You Up'
      : 'Spotify ' + entity.type;
  }

  function loadEmbed() {
    showSelection();
    if (!api && !embedFallback) return;
    const generation = ++embedGeneration;
    clearTimeout(frameTimeout);
    embedController?.destroy();
    embedController = null;
    embedPlaying = false;
    embed.hidden = true;
    const directPaused = embedFallback && localSelected;
    switchButton.hidden = !directPaused;
    loadStatus.textContent = directPaused ? 'Spotify player closed for local playback.' : 'Loading Spotify player…';
    if (directPaused) {
      embed.replaceChildren();
      return;
    }

    const height = entity.type === 'track' ? 80 : 352;
    const placeholder = document.createElement('div');
    embed.replaceChildren(placeholder);
    embed.dataset.size = entity.type === 'track' ? 'compact' : 'collection';
    let blocked = false;
    const finish = loaded => {
      if (generation !== embedGeneration || blocked) return;
      clearTimeout(frameTimeout);
      const frame = embed.querySelector('iframe');
      if (loaded && frame) frame.dataset.wavelineReady = '';
      embed.hidden = !loaded;
      loadStatus.textContent = loaded ? '' : 'The player didn’t load. Use Open in Spotify above.';
      if (loaded && frame && document.activeElement === loadStatus) frame.focus({ preventScroll: true });
    };
    frameTimeout = setTimeout(() => finish(false), 7000);

    if (embedFallback) {
      const frame = document.createElement('iframe');
      frame.addEventListener('load', () => finish(true), { once: true });
      frame.addEventListener('error', () => finish(false), { once: true });
      frame.addEventListener('securitypolicyviolation', event => {
        if (event.effectiveDirective !== 'frame-src') return;
        finish(false);
        blocked = true;
      });
      frame.src = open + '/embed/' + entity.type + '/' + entity.id;
      frame.title = 'Spotify ' + entity.type + ' player';
      frame.allow = 'autoplay; clipboard-write; encrypted-media; fullscreen; picture-in-picture';
      frame.allowFullscreen = true;
      frame.width = '100%';
      frame.height = String(height);
      frame.referrerPolicy = 'strict-origin-when-cross-origin';
      placeholder.replaceWith(frame);
      return;
    }

    api.createController(placeholder, { url: contentUrl(entity), width: '100%', height }, controller => {
      if (generation !== embedGeneration) {
        controller.destroy();
        return;
      }
      embedController = controller;
      embed.querySelector('iframe')?.setAttribute('title', 'Spotify ' + entity.type + ' player');
      controller.addListener('ready', () => finish(true));
      function started() {
        if (generation !== embedGeneration || embedPlaying) return;
        embedPlaying = true;
        if (ownedDevice || busy) pauseOwnedDevice();
        emitPlay('embed');
      }
      controller.addListener('playback_started', started);
      controller.addListener('playback_update', ({ data }) => {
        if (generation !== embedGeneration) return;
        if (data?.isPaused === true) embedPlaying = false;
        if (data?.isPaused === false && !data.isBuffering) started();
      });
    });
  }

  $('link-form').addEventListener('submit', event => {
    event.preventDefault();
    const next = parseLink(link.value);
    link.setAttribute('aria-invalid', String(!next));
    if (!next) {
      embedStatus.textContent = 'Paste a Spotify track, album, or playlist link.';
      return;
    }
    entity = next;
    embedStatus.textContent = '';
    loadEmbed();
  });

  switchButton.addEventListener('click', () => {
    localSelected = false;
    emitPlay('direct');
    loadEmbed();
    if (switchButton.hidden) loadStatus.focus({ preventScroll: true });
  });

  const script = document.createElement('script');
  script.src = open + '/embed/iframe-api/v1';
  script.async = true;
  script.referrerPolicy = 'no-referrer';
  function useDirectEmbed() {
    if (api || embedFallback) return;
    embedFallback = true;
    loadEmbed();
  }
  const embedTimeout = setTimeout(useDirectEmbed, 2200);
  script.addEventListener('error', useDirectEmbed, { once: true });
  document.addEventListener('securitypolicyviolation', event => {
    if ((event.blockedURI === 'eval' && event.sourceFile?.startsWith('https://embed-cdn.spotifycdn.com/')) ||
        (event.effectiveDirective === 'script-src-elem' && event.blockedURI.startsWith('https://embed-cdn.spotifycdn.com'))) {
      useDirectEmbed();
    }
  });
  window.onSpotifyIframeApiReady = iframeApi => {
    if (embedFallback) return;
    clearTimeout(embedTimeout);
    api = iframeApi;
    loadEmbed();
  };
  showSelection();

  // Only the one-time verifier and state survive navigation. Account credentials stay in memory.
  let signingIn = false;
  let session = null;
  let playback = null;
  let poll = null;
  let busy = false;
  let ownedDevice = null;
  let pausePending = false;
  let retryAt = 0;

  function note(message) {
    status.textContent = message;
  }

  const base64url = bytes => btoa(String.fromCharCode(...bytes))
    .replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  const random = () => base64url(crypto.getRandomValues(new Uint8Array(32)));

  function showSession() {
    setup.hidden = Boolean(session) || Boolean(publicId);
    if (session) advanced.open = true;
    $('refresh').hidden = !session;
    $('disconnect').hidden = !session;
    updateConnectButton();
    renderPlayback();
  }

  connect.addEventListener('click', async () => {
    const clientId = client.value.trim();
    if (!clientPattern.test(clientId) || signingIn) return;
    if (!crypto.subtle || !(location.protocol === 'https:' || ['127.0.0.1', '[::1]'].includes(location.hostname))) {
      note('Use HTTPS or an explicit loopback IP address to connect Spotify.');
      return;
    }
    signingIn = true;
    updateConnectButton();
    try {
      const verifier = random();
      const state = random();
      const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier));
      sessionStorage.setItem(pendingKey, JSON.stringify({ verifier, state, clientId, redirectUri, createdAt: Date.now() }));
      const params = new URLSearchParams({
        client_id: clientId, response_type: 'code', redirect_uri: redirectUri, scope: scopes,
        state, code_challenge_method: 'S256', code_challenge: base64url(new Uint8Array(digest))
      });
      location.assign(accounts + '/authorize?' + params);
    } catch {
      signingIn = false;
      updateConnectButton();
      note('Spotify sign-in needs access to browser session storage.');
    }
  });

  async function requestToken(parameters) {
    const response = await fetch(accounts + '/api/token', {
      method: 'POST', body: new URLSearchParams(parameters),
      credentials: 'omit', redirect: 'error', cache: 'no-store'
    });
    if (!response.ok) throw new Error('Spotify sign-in failed');
    const data = await response.json();
    if (typeof data.access_token !== 'string' || !data.access_token ||
        !Number.isFinite(data.expires_in) || data.expires_in <= 0) throw new Error('Spotify sign-in failed');
    return {
      access: data.access_token,
      refresh: typeof data.refresh_token === 'string' ? data.refresh_token : null,
      expiresAt: Date.now() + data.expires_in * 1000
    };
  }

  async function finishSignIn() {
    const url = new URL(location.href);
    const code = url.searchParams.get('code');
    const state = url.searchParams.get('state');
    const failure = url.searchParams.has('error');
    if (!url.searchParams.has('code') && !failure) return;
    for (const param of ['code', 'state', 'error', 'error_description']) url.searchParams.delete(param);
    history.replaceState(history.state, '', url.pathname + url.search + url.hash);

    signingIn = true;
    updateConnectButton();
    try {
      const saved = JSON.parse(sessionStorage.getItem(pendingKey));
      if (saved && clientPattern.test(saved.clientId || '')) client.value = saved.clientId;
      // Oracle forwards the stable registered callback to this site's immutable release.
      const onCallbackPage = location.pathname === callbackPath ||
        (callbackPath === '/lab/waveline/' && /^\/lab\/waveline\/r-[0-9a-f]{12}\/$/.test(location.pathname));
      if (!saved || !state || state !== saved.state || saved.redirectUri !== redirectUri ||
          !onCallbackPage ||
          !Number.isFinite(saved.createdAt) || Date.now() - saved.createdAt > 600000 ||
          !clientPattern.test(saved.clientId || '') || !/^[\w-]{43}$/.test(saved.verifier || '')) {
        note('Could not verify the Spotify sign-in. Start again from this tab.');
        return;
      }
      sessionStorage.removeItem(pendingKey);
      if (failure || !code) {
        note('Spotify sign-in was cancelled or denied.');
        return;
      }
      const credential = await requestToken({
        grant_type: 'authorization_code', code, redirect_uri: saved.redirectUri,
        client_id: saved.clientId, code_verifier: saved.verifier
      });
      session = { clientId: saved.clientId, credential, refreshTask: null };
      note('');
      showSession();
      refreshPlayback();
    } catch {
      note('Could not complete Spotify sign-in. Check your app settings and try again.');
    } finally {
      signingIn = false;
      updateConnectButton();
    }
  }

  class SpotifyError extends Error {
    constructor(statusCode) {
      super('Spotify request failed');
      this.statusCode = statusCode;
    }
  }

  async function renew(current) {
    if (!current.credential.refresh) throw new SpotifyError(401);
    if (!current.refreshTask) {
      current.refreshTask = requestToken({
        grant_type: 'refresh_token', client_id: current.clientId, refresh_token: current.credential.refresh
      }).then(credential => {
        credential.refresh ||= current.credential.refresh;
        current.credential = credential;
        return credential;
      }).catch(() => { throw new SpotifyError(401); }).finally(() => { current.refreshTask = null; });
    }
    return current.refreshTask;
  }

  async function playerRequest(current, endpoint = '', method = 'GET', params) {
    if (Date.now() < retryAt) throw new SpotifyError(429);
    const url = playerApi + endpoint + (params ? '?' + new URLSearchParams(params) : '');
    const send = credential => fetch(url, {
      method, headers: { Authorization: 'Bearer ' + credential.access },
      credentials: 'omit', redirect: 'error', cache: 'no-store'
    });
    let credential = current.credential;
    if (credential.expiresAt < Date.now() + 15000) credential = await renew(current);
    if (current !== session) return null;
    let response = await send(credential);
    if (response.status === 401 && current === session) {
      credential = current.credential === credential ? await renew(current) : current.credential;
      if (current !== session) return null;
      response = await send(credential);
    }
    if (response.status === 429 && current === session) {
      const seconds = Number(response.headers.get('Retry-After')) || 30;
      retryAt = Date.now() + Math.max(1, seconds) * 1000;
    }
    if (!response.ok) throw new SpotifyError(response.status);
    return response.status === 204 ? null : response.json();
  }

  function disconnect(message = 'Spotify disconnected.') {
    session = null;
    playback = null;
    poll = null;
    busy = false;
    ownedDevice = null;
    pausePending = false;
    retryAt = 0;
    showSession();
    note(message);
  }

  function report(error) {
    switch (error.statusCode) {
      case 401: disconnect('Spotify sign-in expired. Connect again.'); break;
      case 403: note('Spotify denied this request. Check Premium, the app allowlist, and device restrictions.'); break;
      case 404: note('No active Spotify device. Start playback in Spotify, then refresh.'); break;
      case 429: note('Spotify is limiting requests. Try again in a moment.'); break;
      default: note('Could not reach Spotify. Try again.');
    }
  }

  function updateArt(item) {
    const image = item?.album?.images?.[0] || item?.images?.[0];
    let url;
    try {
      const candidate = new URL(image?.url);
      if (candidate.protocol === 'https:' && !candidate.username && !candidate.password &&
          ['i.scdn.co', 'image-cdn-ak.spotifycdn.com', 'image-cdn-fa.spotifycdn.com'].includes(candidate.host)) url = candidate.href;
    } catch {
      // Missing or invalid artwork is omitted.
    }
    art.hidden = !url;
    if (url && art.getAttribute('src') !== url) art.src = url;
    if (!url) art.removeAttribute('src');
    const alt = item?.album?.name || item?.name;
    art.alt = url && alt ? alt + ' cover' : '';
  }

  function setText(element, text) {
    if (element.textContent !== text) element.textContent = text;
  }

  function activeDevice() {
    return playback?.device?.is_active ? playback.device : null;
  }

  function renderPlayback() {
    const device = activeDevice();
    const item = playback?.item;
    const playing = Boolean(playback?.is_playing);
    $('now').hidden = !session || !(device || item);
    $('controls').hidden = !session || !device;
    setText(track, item?.name || 'No track playing');
    const itemId = parseLink(item?.external_urls?.spotify || '');
    if (itemId) track.href = contentUrl(itemId);
    else track.removeAttribute('href');
    setText($('artist'), item?.artists?.map(artist => artist.name).filter(Boolean).join(', ') || item?.show?.name || '');
    setText($('device'), device ? 'Active device · ' + (device.name || 'Spotify') : '');
    updateArt(item);
    const allowed = !busy && Boolean(device?.id) && !device.is_restricted;
    const disallowed = playback?.actions?.disallows || playback?.actions || {};
    $('prev').disabled = !allowed || Boolean(disallowed.skipping_prev);
    $('next').disabled = !allowed || Boolean(disallowed.skipping_next);
    toggle.disabled = !allowed || Boolean(disallowed[playing ? 'pausing' : 'resuming']);
    toggle.textContent = playing ? 'Pause Spotify' : 'Play Spotify';
    const hasVolume = Number.isFinite(device?.volume_percent);
    volume.disabled = !allowed || !device.supports_volume || !hasVolume;
    if (document.activeElement !== volume || volume.disabled) volume.value = hasVolume ? device.volume_percent : 0;
    $('refresh').disabled = busy || Boolean(poll);
  }

  function refreshPlayback() {
    if (!session || busy || poll) return;
    const current = session;
    poll = playerRequest(current);
    renderPlayback();
    poll.then(data => {
      if (session !== current) return;
      playback = data;
      if (ownedDevice && activeDevice()?.id !== ownedDevice) ownedDevice = null;
      const device = activeDevice();
      note(!device ? 'Open Spotify on a device and start a track, then refresh.' :
        device.is_restricted || !device.id ? 'Playback controls are unavailable on this Spotify device.' :
        !device.supports_volume ? 'This Spotify device does not support remote volume.' : '');
    }).catch(error => {
      if (session === current) report(error);
    }).finally(() => {
      if (session !== current) return;
      poll = null;
      renderPlayback();
    });
  }

  async function command(action, deviceId, value) {
    if (!session || busy || !deviceId) return;
    const current = session;
    busy = true;
    renderPlayback();
    const method = action === 'previous' || action === 'next' ? 'POST' : 'PUT';
    const params = { device_id: deviceId };
    let failed = false;
    if (action === 'volume') params.volume_percent = value;
    try {
      // Let an earlier GET settle before sending a write so it cannot overwrite the new UI.
      if (poll) await poll.catch(() => {});
      if (current !== session) return;
      await playerRequest(current, '/' + action, method, params);
      if (current !== session) return;
      if (action === 'pause' && ownedDevice === deviceId) ownedDevice = null;
      if (action === 'play' || (method === 'POST' && playback?.is_playing)) {
        ownedDevice = deviceId;
        if (!pausePending) {
          embedController?.pause();
          emitPlay('connect');
        }
      }
      note('');
    } catch (error) {
      failed = true;
      if (current === session) report(error);
    } finally {
      if (current === session) {
        busy = false;
        if (pausePending) pauseOwnedDevice();
        else if (!failed) refreshPlayback();
        renderPlayback();
      }
    }
  }

  function pauseOwnedDevice() {
    if (busy) {
      pausePending = true;
      return;
    }
    pausePending = false;
    if (ownedDevice) {
      const device = ownedDevice;
      ownedDevice = null;
      command('pause', device);
    } else {
      refreshPlayback();
    }
  }

  window.addEventListener('waveline:local-play', () => {
    localSelected = true;
    if (embedFallback) loadEmbed();
    else embedController?.pause();
    if (ownedDevice || busy) pauseOwnedDevice();
  });
  $('refresh').addEventListener('click', refreshPlayback);
  $('disconnect').addEventListener('click', () => disconnect());
  $('prev').addEventListener('click', () => command('previous', activeDevice()?.id));
  $('next').addEventListener('click', () => command('next', activeDevice()?.id));
  toggle.addEventListener('click', () => command(playback?.is_playing ? 'pause' : 'play', activeDevice()?.id));
  volume.addEventListener('change', () => command('volume', activeDevice()?.id, Number(volume.value)));
  setInterval(() => { if (!document.hidden) refreshPlayback(); }, 6000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) refreshPlayback(); });
  window.addEventListener('pageshow', event => {
    if (!event.persisted || !signingIn) return;
    signingIn = false;
    updateConnectButton();
  });

  client.value = publicId;
  $('callback').textContent = redirectUri;
  client.addEventListener('input', updateConnectButton);
  showSession();
  // Remove callback parameters before requesting any third-party resources.
  finishSignIn();
  document.head.append(script);
})();

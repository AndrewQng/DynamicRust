(() => {
  const host = location.hostname.toLowerCase();

  function isPressed(el) {
    if (!el) return false;
    const aria = (el.getAttribute('aria-pressed') || '').toLowerCase();
    if (aria === 'true') return true;
    if (aria === 'false') return false;
    const cls = (el.className || '').toString().toLowerCase();
    return cls.includes('active') || cls.includes('selected') || cls.includes('m-active');
  }

  function clickVisible(el) {
    if (!el) return false;
    el.click();
    return true;
  }

  function getSpotifyState() {
    const shuf = document.querySelector('[data-testid="control-button-shuffle"]');
    const rep = document.querySelector('[data-testid="control-button-repeat"]');
    const like =
      document.querySelector('[data-testid="add-button"][aria-checked]') ||
      document.querySelector('[data-testid="now-playing-widget"] button[aria-checked]') ||
      document.querySelector('[data-testid="NowPlayingBar"] button[aria-checked]') ||
      document.querySelector('footer button[aria-label*="Like"], footer button[aria-label*="Save"], footer button[aria-label*="Remove from"]');

    const shufActive = shuf ? (shuf.getAttribute('aria-checked') === 'true' || isPressed(shuf)) : false;
    let repeat = 0;
    if (rep) {
      const ariaChecked = (rep.getAttribute('aria-checked') || '').toLowerCase();
      const label = (rep.getAttribute('aria-label') || '').toLowerCase();
      if (ariaChecked === 'mixed' || label.includes('repeat one') || label.includes('lặp lại một') || label.includes('1')) {
        repeat = 2;
      } else if (ariaChecked === 'true' || isPressed(rep)) {
        repeat = 1;
      }
    }
    const liked = like
      ? like.getAttribute('aria-checked') === 'true' || isPressed(like)
      : null;

    return {
      source: 'spotify',
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? shufActive : null,
      repeat: rep ? repeat : null,
      liked,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function getYtmState() {
    const shuf = document.querySelector(
      'ytmusic-player-bar .shuffle button, ytmusic-player-bar yt-icon-button.shuffle, ytmusic-player-bar tp-yt-paper-icon-button.shuffle, ytmusic-player-bar button[aria-label*="Shuffle" i], ytmusic-player-bar button[aria-label*="Phát ngẫu nhiên" i], ytmusic-player-bar button[aria-label*="Trộn" i]'
    );
    let rep = document.querySelector(
      'ytmusic-player-bar .repeat button, ytmusic-player-bar yt-icon-button.repeat, ytmusic-player-bar tp-yt-paper-icon-button.repeat, ytmusic-player-bar button[aria-label*="Repeat" i], ytmusic-player-bar button[aria-label*="Phát lại" i], ytmusic-player-bar button[aria-label*="Lặp" i], ytmusic-player-bar button[aria-label*="循环"], ytmusic-player-bar button[aria-label*="重复"]'
    );
    if (!rep && shuf) {
      const btns = Array.from(
        document.querySelectorAll('ytmusic-player-bar .right-controls-buttons button, ytmusic-player-bar .right-controls-buttons yt-icon-button')
      );
      const idx = btns.indexOf(shuf);
      if (idx > 0) {
        const cand = btns[idx - 1];
        const lbl = (cand?.getAttribute('aria-label') || '').toLowerCase();
        if (!lbl.includes('mute') && !lbl.includes('volume') && !lbl.includes('tắt tiếng') && !lbl.includes('âm lượng')) {
          rep = cand;
        }
      }
    }
    const like = document.querySelector(
      'ytmusic-player-bar #like-button-renderer #button-shape-like button, ytmusic-player-bar yt-button-shape#button-shape-like button'
    );

    let repeat = 0;
    const bar = document.querySelector('ytmusic-player-bar');
    const repMode = (bar?.getAttribute('repeat-mode_') || bar?.getAttribute('repeat-mode') || '').toUpperCase();
    if (repMode === 'ONE') {
      repeat = 2;
    } else if (repMode === 'ALL') {
      repeat = 1;
    } else if (repMode === 'NONE') {
      repeat = 0;
    } else if (rep) {
      const lbl = (rep.getAttribute('aria-label') || '').toLowerCase();
      if (lbl.includes('one') || lbl.includes('một') || lbl.includes('1')) repeat = 2;
      else if (lbl.includes('all') || lbl.includes('tất cả')) repeat = 1;
      else if (lbl.includes('off') || lbl.includes('tắt')) repeat = 0;
      else if (isPressed(rep)) repeat = 1;
    }

    const liked = like ? isPressed(like) : null;
    return {
      source: 'ytmusic',
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? isPressed(shuf) : null,
      repeat: rep ? repeat : null,
      liked,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function getYouTubeState() {
    const shuf = document.querySelector(
      '#playlist-actions button[aria-label*="Shuffle"], #playlist button[aria-label*="Shuffle"], #playlist button[aria-label*="Phát ngẫu nhiên"], #playlist button[aria-label*="Trộn"]'
    );
    const repBtn = document.querySelector(
      '#playlist-actions button[aria-label*="Loop"], #playlist button[aria-label*="Loop"], #playlist button[aria-label*="Lặp"], ytd-playlist-loop-button-renderer button'
    );
    const like = document.querySelector('ytd-watch-metadata like-button-view-model button, #segmented-like-button button');
    const video = document.querySelector('video.html5-main-video');

    let repeat = 0;
    if (video?.loop) {
      repeat = 2;
    } else if (repBtn && isPressed(repBtn)) {
      repeat = 1;
    }

    const liked = like ? isPressed(like) : null;
    return {
      source: 'youtube',
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(repBtn || video),
      can_like: Boolean(like),
      shuffle: shuf ? isPressed(shuf) : null,
      repeat,
      liked,
      shufEl: shuf,
      repEl: repBtn,
      likeEl: like,
      videoEl: video,
    };
  }

  function getSoundCloudState() {
    const shuf = document.querySelector('.playControls__shuffle .shuffleControl, button.shuffleControl');
    const rep = document.querySelector('.playControls__repeat .repeatControl, button.repeatControl');
    const like = document.querySelector('.playControls__soundBadge .playbackSoundBadge__like, .playControls button.sc-button-like');

    let repeat = 0;
    if (rep) {
      const cls = (rep.className || '').toLowerCase();
      if (cls.includes('m-one')) repeat = 2;
      else if (cls.includes('m-all') || cls.includes('m-active') || isPressed(rep)) repeat = 1;
    }

    const liked = like
      ? like.classList.contains('sc-button-selected') || isPressed(like)
      : null;
    const shufActive = shuf ? shuf.classList.contains('m-shuffling') || isPressed(shuf) : false;

    return {
      source: 'soundcloud',
      can_shuffle: Boolean(shuf),
      can_repeat: Boolean(rep),
      can_like: Boolean(like),
      shuffle: shuf ? shufActive : null,
      repeat: rep ? repeat : null,
      liked,
      shufEl: shuf,
      repEl: rep,
      likeEl: like,
    };
  }

  function extractVideoIdFromHref(href) {
    if (!href) return null;
    try {
      const u = new URL(href, location.origin);
      const v = u.searchParams.get('v');
      if (v && /^[A-Za-z0-9_-]{11}$/.test(v)) return v;
    } catch {}
    return null;
  }

  function sliceQueueWindow(items, maxItems = 25) {
    if (items.length <= maxItems) return items;
    const activePos = items.findIndex((it) => it.active);
    const start = activePos >= 0 ? Math.max(0, activePos - 2) : 0;
    return items.slice(start, start + maxItems);
  }

  function getYtmQueue() {
    let nodes = Array.from(
      document.querySelectorAll('ytmusic-player-queue #contents ytmusic-player-queue-item')
    );
    if (!nodes.length) {
      nodes = Array.from(document.querySelectorAll('ytmusic-player-queue-item'));
    }
    const items = [];
    nodes.forEach((el, idx) => {
      const title = (
        el.querySelector('.song-title, yt-formatted-string.song-title')?.textContent || ''
      ).trim();
      if (!title) return;
      const artist = (
        el.querySelector('.byline, yt-formatted-string.byline')?.textContent || ''
      ).trim();
      const duration = (
        el.querySelector('.duration, yt-formatted-string.duration')?.textContent || ''
      ).trim();
      const link = el.querySelector('a[href*="watch?v="]');
      const video_id = extractVideoIdFromHref(link?.href);
      const active = el.hasAttribute('selected');
      items.push({ index: idx, title, artist, duration, video_id, active });
    });
    return sliceQueueWindow(items, 25);
  }

  function getYouTubeQueue() {
    const panelNodes = Array.from(
      document.querySelectorAll(
        'ytd-playlist-panel-renderer #items ytd-playlist-panel-video-renderer'
      )
    );
    if (panelNodes.length) {
      const items = [];
      panelNodes.forEach((el, idx) => {
        const title = (el.querySelector('#video-title')?.textContent || '').trim();
        if (!title) return;
        const artist = (el.querySelector('#byline')?.textContent || '').trim();
        const duration = (
          el.querySelector(
            'ytd-thumbnail-overlay-time-status-renderer #text, .badge-shape-wiz__text'
          )?.textContent || ''
        ).trim();
        const link = el.querySelector('a#wc-endpoint, a[href*="watch?v="]');
        const video_id = extractVideoIdFromHref(link?.href);
        const active = el.hasAttribute('selected');
        items.push({ index: idx, title, artist, duration, video_id, active });
      });
      return sliceQueueWindow(items, 25);
    }

    const sideNodes = Array.from(
      document.querySelectorAll(
        'ytd-watch-next-secondary-results-renderer ytd-compact-video-renderer, ytd-watch-next-secondary-results-renderer yt-lockup-view-model'
      )
    );
    const items = [];
    for (let i = 0; i < sideNodes.length && items.length < 15; i += 1) {
      const el = sideNodes[i];
      const title = (
        el.querySelector(
          '#video-title, h3 a span, .yt-lockup-metadata-view-model-wiz__title span'
        )?.textContent || ''
      ).trim();
      if (!title) continue;
      const artist = (
        el.querySelector(
          '#channel-name #text, ytd-channel-name #text, .yt-content-metadata-view-model-wiz__metadata-row'
        )?.textContent || ''
      ).trim();
      const duration = (
        el.querySelector(
          'ytd-thumbnail-overlay-time-status-renderer #text, .badge-shape-wiz__text'
        )?.textContent || ''
      ).trim();
      const link = el.querySelector('a#thumbnail[href*="watch?v="], a[href*="watch?v="]');
      const video_id = extractVideoIdFromHref(link?.href);
      items.push({ index: i, title, artist, duration, video_id, active: false });
    }
    return items;
  }

  function playQueueItem(source, idx, vid) {
    if (source === 'ytmusic') {
      let nodes = Array.from(
        document.querySelectorAll('ytmusic-player-queue #contents ytmusic-player-queue-item')
      );
      if (!nodes.length) {
        nodes = Array.from(document.querySelectorAll('ytmusic-player-queue-item'));
      }
      const el = Number.isInteger(idx) && idx >= 0 && idx < nodes.length ? nodes[idx] : null;
      if (el) {
        const target =
          el.querySelector(
            'ytmusic-play-button-renderer, .play-button, .left-items, .song-title'
          ) || el;
        target.click();
        return true;
      }
      return false;
    }
    if (source === 'youtube') {
      const panelNodes = Array.from(
        document.querySelectorAll(
          'ytd-playlist-panel-renderer #items ytd-playlist-panel-video-renderer'
        )
      );
      if (Number.isInteger(idx) && idx >= 0 && idx < panelNodes.length) {
        const el = panelNodes[idx];
        const link = el.querySelector('a#wc-endpoint, a[href*="watch?v="]') || el;
        link.click();
        return true;
      }
      if (vid && /^[A-Za-z0-9_-]{11}$/.test(vid)) {
        const link = document.querySelector(`a[href*="watch?v=${vid}"]`);
        if (link) {
          link.click();
          return true;
        }
        location.href = `https://www.youtube.com/watch?v=${vid}`;
        return true;
      }
    }
    return false;
  }

  function getYtVideoId() {
    try {
      const sp = new URLSearchParams(location.search);
      const v = sp.get('v');
      if (v && /^[A-Za-z0-9_-]{11}$/.test(v)) return v;
      const link = document.querySelector(
        'ytmusic-player-bar a.ytp-title-link[href*="watch?v="], a.ytp-title-link[href*="watch?v="], ytmusic-player-bar a[href*="watch?v="]'
      );
      if (link && link.href) {
        const u = new URL(link.href, location.origin);
        const lv = u.searchParams.get('v');
        if (lv && /^[A-Za-z0-9_-]{11}$/.test(lv)) return lv;
      }
    } catch {}
    return null;
  }

  function readSiteState() {
    if (host.includes('open.spotify.com')) return getSpotifyState();
    if (host.includes('music.youtube.com')) return getYtmState();
    if (host.includes('youtube.com')) return getYouTubeState();
    if (host.includes('soundcloud.com')) return getSoundCloudState();
    return null;
  }

  let lastJson = '';
  async function pushState(force = false) {
    if (!chrome?.runtime?.id) return;
    const raw = readSiteState();
    if (!raw) return;
    const payload = {
      source: raw.source,
      shuffle: raw.shuffle,
      repeat: raw.repeat,
      liked: raw.liked,
      can_shuffle: raw.can_shuffle,
      can_repeat: raw.can_repeat,
      can_like: raw.can_like,
      video_id: (raw.source === 'youtube' || raw.source === 'ytmusic') ? getYtVideoId() : null,
      queue:
        raw.source === 'ytmusic'
          ? getYtmQueue()
          : raw.source === 'youtube'
            ? getYouTubeQueue()
            : [],
    };
    const json = JSON.stringify(payload);
    if (!force && json === lastJson) return;
    lastJson = json;
    try {
      await chrome.runtime.sendMessage({ type: 'rustamic-state', payload });
    } catch {
      // Service worker asleep or reloading
    }
  }

  chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
    if (msg?.type !== 'rustamic-cmd') return false;
    if (msg.cmd === 'prepare_nav') {
      document.querySelectorAll('video, audio').forEach((el) => {
        try { el.pause(); } catch {}
      });
      try { window.onbeforeunload = null; } catch {}
      window.addEventListener(
        'beforeunload',
        (e) => {
          e.stopImmediatePropagation();
        },
        { capture: true, once: true }
      );
      sendResponse({ ok: true });
      return true;
    }
    if (msg.cmd === 'pause_bg') {
      document.querySelectorAll('video, audio').forEach((el) => {
        try { el.pause(); } catch {}
      });
      sendResponse({ ok: true });
      return true;
    }
    const st = readSiteState();
    if (!st) {
      sendResponse({ ok: false });
      return true;
    }
    let ok = false;
    if (msg.cmd === 'toggle_shuffle') {
      ok = clickVisible(st.shufEl);
    } else if (msg.cmd === 'cycle_repeat') {
      if (st.repEl) {
        ok = clickVisible(st.repEl);
      } else if (st.videoEl) {
        st.videoEl.loop = !st.videoEl.loop;
        ok = true;
      }
    } else if (msg.cmd === 'toggle_like') {
      ok = clickVisible(st.likeEl);
    } else if (typeof msg.cmd === 'string' && msg.cmd.startsWith('play_queue:')) {
      const rest = msg.cmd.slice('play_queue:'.length);
      const [idxStr, vid] = rest.split('|');
      const idx = Number.parseInt(idxStr, 10);
      ok = playQueueItem(st.source, idx, vid || null);
      setTimeout(() => void pushState(true), 400);
      sendResponse({ ok });
      return true;
    }
    setTimeout(() => void pushState(true), 180);
    sendResponse({ ok });
    return true;
  });

  let debounceTimer = null;
  const observer = new MutationObserver(() => {
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => void pushState(false), 300);
  });
  if (document.body) {
    observer.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['aria-pressed', 'aria-checked', 'aria-label', 'class', 'repeat-mode_'],
    });
  }

  void pushState(true);
  setInterval(() => void pushState(false), 5000);
})();

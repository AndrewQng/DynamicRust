const BRIDGE_BASE = 'http://127.0.0.1:27184';
const ALARM_NAME = 'rustamic-media-keepalive';

let pollPromise = null;
let cachedIconBitmap = null;
let lastDotState = null;

async function ensureAlarm() {
  const existing = await chrome.alarms.get(ALARM_NAME);
  if (!existing) {
    chrome.alarms.create(ALARM_NAME, { periodInMinutes: 1 });
  }
}

async function getBaseIconBitmap() {
  if (cachedIconBitmap) return cachedIconBitmap;
  const res = await fetch(chrome.runtime.getURL('icons/icon-32.png'));
  const blob = await res.blob();
  cachedIconBitmap = await createImageBitmap(blob);
  return cachedIconBitmap;
}

async function updateActionIcon(connected) {
  await chrome.action.setBadgeText({ text: '' });
  if (lastDotState === connected) return;
  lastDotState = connected;

  try {
    const bmp = await getBaseIconBitmap();
    const canvas = new OffscreenCanvas(32, 32);
    const ctx = canvas.getContext('2d');
    ctx.clearRect(0, 0, 32, 32);
    ctx.drawImage(bmp, 0, 0, 32, 32);

    // Bottom-right status dot (green when connected, muted gray when waiting)
    ctx.beginPath();
    ctx.arc(25, 25, 6.2, 0, Math.PI * 2);
    ctx.fillStyle = '#0b1220';
    ctx.fill();

    ctx.beginPath();
    ctx.arc(25, 25, 4.6, 0, Math.PI * 2);
    ctx.fillStyle = connected ? '#22c55e' : '#64748b';
    ctx.fill();

    const imageData = ctx.getImageData(0, 0, 32, 32);
    await chrome.action.setIcon({ imageData: { 32: imageData } });
  } catch {
    // Fallback to static manifest icon if OffscreenCanvas fails
  }
}

async function setConnected(ok) {
  await chrome.storage.session.set({ connected: ok, updatedAt: Date.now() });
  await updateActionIcon(ok);
}

async function pingBridgeStatus() {
  try {
    const res = await fetch(`${BRIDGE_BASE}/status`, {
      method: 'GET',
      cache: 'no-store',
      signal: AbortSignal.timeout(2500),
    });
    const ok = res.ok;
    await setConnected(ok);
    return ok;
  } catch {
    await setConnected(false);
    return false;
  }
}

async function pickTargetMediaTab() {
  const tabs = await chrome.tabs.query({
    url: [
      '*://open.spotify.com/*',
      '*://music.youtube.com/*',
      '*://www.youtube.com/*',
      '*://soundcloud.com/*',
    ],
  });
  if (!tabs.length) return null;
  tabs.sort((a, b) => {
    const score = (t) => (t.audible ? 100 : 0) + (t.active ? 20 : 0) + (t.pinned ? 5 : 0);
    return score(b) - score(a);
  });
  return tabs[0];
}

async function dispatchCommandToTab(cmd) {
  if (cmd.startsWith('navigate:')) {
    const url = cmd.slice('navigate:'.length);
    if (!url.startsWith('https://music.youtube.com/') && !url.startsWith('https://www.youtube.com/')) {
      return;
    }
    const ytTabs = await chrome.tabs.query({
      url: ['*://music.youtube.com/*', '*://www.youtube.com/*'],
    });
    const preferYtm = url.startsWith('https://music.youtube.com/');
    ytTabs.sort((a, b) => {
      const score = (t) =>
        (preferYtm && (t.url || '').includes('music.youtube.com') ? 200 : 0) +
        (t.audible ? 100 : 0) +
        (t.active ? 20 : 0);
      return score(b) - score(a);
    });
    const tab = ytTabs[0];
    if (tab && typeof tab.id === 'number') {
      try {
        await chrome.tabs.sendMessage(tab.id, { type: 'rustamic-cmd', cmd: 'prepare_nav' });
      } catch {
        // Content script may not be attached yet
      }
      await new Promise((r) => setTimeout(r, 40));
      try {
        await chrome.tabs.update(tab.id, { url });
      } catch {}
    } else {
      try {
        await chrome.tabs.create({ url, active: false });
      } catch {}
    }
    return;
  }
  if (cmd.startsWith('play_queue:')) {
    const ytTabs = await chrome.tabs.query({
      url: ['*://music.youtube.com/*', '*://www.youtube.com/*'],
    });
    ytTabs.sort((a, b) => {
      const score = (t) =>
        (t.audible ? 200 : 0) +
        ((t.url || '').includes('music.youtube.com') ? 40 : 0) +
        (t.active ? 20 : 0);
      return score(b) - score(a);
    });
    const tab = ytTabs[0];
    if (tab && typeof tab.id === 'number') {
      try {
        await chrome.tabs.sendMessage(tab.id, { type: 'rustamic-cmd', cmd });
      } catch {}
    }
    return;
  }
  const tab = await pickTargetMediaTab();
  if (!tab || typeof tab.id !== 'number') return;
  try {
    await chrome.tabs.sendMessage(tab.id, { type: 'rustamic-cmd', cmd });
  } catch {
    // Tab content script not ready
  }
}

async function forwardState(payload) {
  try {
    const res = await fetch(`${BRIDGE_BASE}/state`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
      cache: 'no-store',
      signal: AbortSignal.timeout(2000),
    });
    if (res.ok) {
      await setConnected(true);
    }
  } catch {
    await setConnected(false);
  }
}

async function runPollLoop() {
  await ensureAlarm();
  let errs = 0;

  while (errs < 2) {
    try {
      const { lastSeq = 0, sessionId = '' } = await chrome.storage.session.get({
        lastSeq: 0,
        sessionId: '',
      });
      const qs = sessionId
        ? `after=${lastSeq}&session=${encodeURIComponent(sessionId)}`
        : `after=${lastSeq}`;
      const res = await fetch(`${BRIDGE_BASE}/poll?${qs}`, {
        method: 'GET',
        cache: 'no-store',
        signal: AbortSignal.timeout(22000),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      errs = 0;
      await setConnected(true);
      const data = await res.json();
      const nextSid = typeof data?.sessionId === 'string' ? data.sessionId : sessionId;
      const sidChanged = Boolean(nextSid && sessionId && nextSid !== sessionId);
      const nextSeq = typeof data?.seq === 'number' ? data.seq : sidChanged ? 0 : lastSeq;
      await chrome.storage.session.set({ lastSeq: nextSeq, sessionId: nextSid });
      if (typeof data?.cmd === 'string' && data.cmd) {
        await dispatchCommandToTab(data.cmd);
      }
    } catch {
      errs += 1;
      if (errs < 2) {
        await new Promise((r) => setTimeout(r, 1200));
      }
    }
  }
  await setConnected(false);
}

function ensurePollLoop() {
  if (!pollPromise) {
    pollPromise = (async () => {
      try {
        await runPollLoop();
      } finally {
        pollPromise = null;
      }
    })();
  }
  return pollPromise;
}

chrome.runtime.onInstalled.addListener(() => {
  void updateActionIcon(false);
  void ensureAlarm();
  void ensurePollLoop();
});

chrome.runtime.onStartup.addListener(() => {
  void updateActionIcon(false);
  void ensureAlarm();
  void ensurePollLoop();
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === ALARM_NAME) {
    void ensurePollLoop();
  }
});

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    if (msg?.type === 'rustamic-state' && msg.payload) {
      await forwardState(msg.payload);
      void ensurePollLoop();
      sendResponse({ ok: true });
      return;
    }
    if (msg?.type === 'rustamic-reconnect') {
      const connected = await pingBridgeStatus();
      void ensurePollLoop();
      sendResponse({ connected, checkedAt: Date.now() });
      return;
    }
    if (msg?.type === 'rustamic-get-status') {
      const connected = await pingBridgeStatus();
      void ensurePollLoop();
      sendResponse({ connected, checkedAt: Date.now() });
      return;
    }
    sendResponse({ ok: false });
  })();
  return true;
});

void updateActionIcon(false);
void ensureAlarm();
void ensurePollLoop();

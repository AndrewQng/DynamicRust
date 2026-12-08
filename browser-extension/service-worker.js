const BRIDGE_BASE = 'http://127.0.0.1:27184';
const ALARM_NAME = 'rustamic-media-keepalive';

let pollPromise = null;

async function ensureAlarm() {
  const existing = await chrome.alarms.get(ALARM_NAME);
  if (!existing) {
    chrome.alarms.create(ALARM_NAME, { periodInMinutes: 1 });
  }
}

async function setConnected(ok) {
  await chrome.storage.session.set({ connected: ok, updatedAt: Date.now() });
  await chrome.action.setBadgeText({ text: ok ? 'ON' : '' });
  if (ok) {
    await chrome.action.setBadgeBackgroundColor({ color: '#0ea5e9' });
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
      const { lastSeq = 0 } = await chrome.storage.session.get({ lastSeq: 0 });
      const res = await fetch(`${BRIDGE_BASE}/poll?after=${lastSeq}`, {
        method: 'GET',
        cache: 'no-store',
        signal: AbortSignal.timeout(22000),
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      errs = 0;
      await setConnected(true);
      const data = await res.json();
      if (typeof data?.seq === 'number') {
        await chrome.storage.session.set({ lastSeq: data.seq });
      }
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
  void ensureAlarm();
  void ensurePollLoop();
});

chrome.runtime.onStartup.addListener(() => {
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
    if (msg?.type === 'rustamic-get-status' || msg?.type === 'rustamic-reconnect') {
      void ensurePollLoop();
      const st = await chrome.storage.session.get({ connected: false });
      sendResponse(st);
      return;
    }
    sendResponse({ ok: false });
  })();
  return true;
});

void ensureAlarm();
void ensurePollLoop();

const pill = document.getElementById('pill');
const statusText = document.getElementById('statusText');
const connectBar = document.getElementById('connectBar');
const btn = document.getElementById('reconnectBtn');
const btnLabel = document.getElementById('btnLabel');

let busy = false;
let confirmTimer = null;

function setVisualState(mode) {
  pill.classList.remove('is-connecting', 'is-connected');
  if (mode === 'connecting') {
    pill.classList.add('is-connecting');
    statusText.textContent = 'Connecting...';
    connectBar.classList.add('active');
  } else if (mode === 'connected') {
    pill.classList.add('is-connected');
    statusText.textContent = 'Connected';
    connectBar.classList.remove('active');
  } else {
    statusText.textContent = 'Offline';
    connectBar.classList.remove('active');
  }
}

async function checkConnection(isManual) {
  if (busy) return;
  busy = true;
  if (confirmTimer) {
    clearTimeout(confirmTimer);
    confirmTimer = null;
  }

  btn.disabled = true;
  btn.classList.remove('is-confirmed', 'is-failed');
  if (isManual) {
    btn.classList.add('is-busy');
    btnLabel.textContent = 'Connecting...';
  }
  setVisualState('connecting');

  let connected = false;
  try {
    const [res] = await Promise.all([
      chrome.runtime.sendMessage({
        type: isManual ? 'rustamic-reconnect' : 'rustamic-get-status',
      }),
      isManual ? new Promise((r) => setTimeout(r, 420)) : Promise.resolve(),
    ]);
    connected = Boolean(res?.connected);
  } catch {
    connected = false;
  }

  btn.classList.remove('is-busy');
  setVisualState(connected ? 'connected' : 'offline');

  if (isManual) {
    btn.classList.add(connected ? 'is-confirmed' : 'is-failed');
    btnLabel.textContent = connected ? '\u2713 Connected' : 'Rustamic not running';
    confirmTimer = setTimeout(() => {
      btn.classList.remove('is-confirmed', 'is-failed');
      btnLabel.textContent = 'Reconnect';
      btn.disabled = false;
      busy = false;
    }, 1800);
  } else {
    btn.disabled = false;
    busy = false;
  }
}

btn.addEventListener('click', () => {
  void checkConnection(true);
});

void checkConnection(false);

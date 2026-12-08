async function refreshStatus(reconnect = false) {
  const dot = document.getElementById('dot');
  const status = document.getElementById('status');
  try {
    const res = await chrome.runtime.sendMessage({
      type: reconnect ? 'rustamic-reconnect' : 'rustamic-get-status',
    });
    const on = Boolean(res?.connected);
    dot.classList.toggle('on', on);
    status.textContent = on ? 'Connected to Rustamic' : 'Waiting for Rustamic...';
  } catch {
    dot.classList.remove('on');
    status.textContent = 'Bridge unavailable';
  }
}

document.getElementById('reconnect').addEventListener('click', () => {
  void refreshStatus(true);
});

void refreshStatus(false);

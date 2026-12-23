(() => {
  const root = document.documentElement;
  if (root.hasAttribute('data-theme-locked')) return;
  try {
    const asset = document.currentScript?.src;
    const path = root.dataset.stationPath ?? (asset ? new URL(asset).pathname.replace(/\/static\/theme\.js$/, '') : '/admin');
    const key = path === '/admin' ? 'station_theme' : `station_panel:${path}:station_theme`;
    const saved = localStorage.getItem(key);
    if (saved === 'light' || saved === 'dark' || saved === 'auto') {
      root.dataset.theme = saved;
    }
  } catch {
    // The default still applies when the browser blocks storage.
  }
})();

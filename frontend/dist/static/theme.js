(() => {
  const root = document.documentElement;
  if (root.hasAttribute('data-theme-locked')) return;
  try {
    const saved = localStorage.getItem('stationmaster_theme');
    if (saved === 'light' || saved === 'dark' || saved === 'auto') {
      root.dataset.theme = saved;
    }
  } catch {
    // The default still applies when the browser blocks storage.
  }
})();

(() => {
  const root = document.documentElement;
  if (root.hasAttribute('data-theme-locked')) return;
  try {
    const asset = document.currentScript?.src;
    const path = root.dataset.activeadminPath ?? (asset ? new URL(asset).pathname.replace(/\/static\/theme\.js$/, '') : '/admin');
    const key = (name) => path === '/admin' ? `${name}_theme` : `${name}_panel:${path}:${name}_theme`;
    // `station` is the old name, until the panel has moved it.
    const saved = localStorage.getItem(key('activeadmin')) ?? localStorage.getItem(key('station'));
    if (saved === 'light' || saved === 'dark' || saved === 'auto') {
      root.dataset.theme = saved;
    }
  } catch {
    // The default still applies when the browser blocks storage.
  }
})();

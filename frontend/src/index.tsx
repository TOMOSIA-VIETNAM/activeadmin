// First: the others read what it moves.
import './lib/renamedStorage';
import { createRoot } from 'react-dom/client';
import App from './app/App';
import './index.css';
import { watchLinks } from './app/route';
import { apiPath, panelPath } from './lib/panelPath';
import { request } from './api/api';

// The built page inserts this before the panel. The dev server does not, so
// load it here when it is missing. Pages, fields, views and slots read it
// on the first render.
function appScript(): Promise<void> {
  if (window.activeadmin) return Promise.resolve();
  return new Promise((resolve) => {
    const script = document.createElement('script');
    script.src = panelPath('custom.js');
    script.onload = () => resolve();
    script.onerror = () => resolve();
    document.head.appendChild(script);
  });
}

watchLinks();
void appScript().then(() => {
  // For the app's scripts to call the routes added with `ActiveAdmin::routes`.
  if (window.activeadmin) {
    window.activeadmin.request = (path, { method, body } = {}) => request(apiPath(`x/${path}`), method, body);
  }
  createRoot(document.getElementById('root')!).render(<App />);
});

import { createRoot } from 'react-dom/client';
import App from './app/App';
import './index.css';
import { watchLinks } from './app/route';

// Before the first render, which reads the address.
watchLinks();
createRoot(document.getElementById('root')!).render(<App />);

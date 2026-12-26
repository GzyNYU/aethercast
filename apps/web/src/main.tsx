import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { isDesktopRuntime } from './lib/transport';
import './index.css';

// Register offline-capable PWA Service Worker in Web / Mobile browser mode
if (!isDesktopRuntime() && 'serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    navigator.serviceWorker.register('/sw.js').catch(() => {});
  });
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

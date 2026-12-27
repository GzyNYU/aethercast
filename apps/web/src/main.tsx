import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './App';
import { isDesktopRuntime } from './lib/transport';
import { initWasmMath } from './lib/wasmMath';
import './index.css';

// Initialize Rust/WASM meteorological math engine in browser/PWA mode
void initWasmMath();

// Register subpath-safe offline-capable PWA Service Worker in Web / Mobile browser mode
if (!isDesktopRuntime() && 'serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    const swUrl = `${import.meta.env.BASE_URL}sw.js`;
    navigator.serviceWorker.register(swUrl).catch(() => {});
  });
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

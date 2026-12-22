import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.jsx'

// UI v2: follow the shell's light/dark choice (same origin, same key);
// a change in the shell reaches a framed room through the storage event.
function applyTheme() {
  let theme = 'dark'
  try { theme = localStorage.getItem('macksie.theme') || 'dark' } catch { /* private mode */ }
  document.documentElement.dataset.theme = theme === 'light' ? 'light' : 'dark'
}
applyTheme()
window.addEventListener('storage', (event) => { if (event.key === 'macksie.theme') applyTheme() })
import './styles/controls.css' // run 17: loads LAST — the professional control rules override per-page chrome
import './styles/room.css' // round 2: the room interiors — loads after controls so the craft wins
import './styles/lapis.css' // the lapis finish (2026-12-22): tokens and shared controls, loads last

createRoot(document.getElementById('root')).render(
  <StrictMode>
    <App />
  </StrictMode>,
)

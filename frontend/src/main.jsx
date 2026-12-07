import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.jsx'
import './styles/controls.css' // run 17: loads LAST — the professional control rules override per-page chrome
import './styles/room.css' // round 2: the room interiors — loads after controls so the craft wins

createRoot(document.getElementById('root')).render(
  <StrictMode>
    <App />
  </StrictMode>,
)

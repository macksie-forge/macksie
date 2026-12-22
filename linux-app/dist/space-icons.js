"use strict";
/* Macksie space icons (UI v2, 2026-12-16).
 * One outline glyph per space of the butterfly, drawn on a 24x24
 * grid with a 1.6 stroke, round caps and joins. Original drawings for
 * Macksie. The same table feeds the desktop shell, the website and the
 * Android/TV faces so every surface shows the same picture for a space.
 */
const SPACE_ICONS = {
  1: '<path d="M4 5h16v11H9.5L5 20v-4H4z"/>', // Talk
  2: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3.5 7l8.5 6 8.5-6"/>', // Mail
  3: '<path d="M7 8h10a4.5 4.5 0 0 1 4.5 4.5v.5a4 4 0 0 1-7.2 2.4L13.5 14h-3l-.8 1.4A4 4 0 0 1 2.5 13v-.5A4.5 4.5 0 0 1 7 8z"/><path d="M7.5 10.5v3.5M5.75 12.25h3.5"/><circle cx="16" cy="11.25" r=".6"/><circle cx="17.75" cy="13" r=".6"/>', // Melee
  4: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.6 3.8 5.6 3.8 9s-1.3 6.4-3.8 9M12 3C9.5 5.6 8.2 8.6 8.2 12s1.3 6.4 3.8 9"/>', // Lantern
  5: '<rect x="3.5" y="8" width="17" height="4" rx="1"/><path d="M5 12v8h14v-8M12 8v12M12 8C10.5 4.5 6.5 4 6.5 6.5S12 8 12 8zm0 0c1.5-3.5 5.5-4 5.5-1.5S12 8 12 8z"/>', // Gifts
  6: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20c0-3.6 2.9-6 6.5-6s6.5 2.4 6.5 6M19 8v6M16 11h6"/>', // Invite
  7: '<rect x="3" y="4.5" width="18" height="15" rx="2"/><circle cx="9" cy="10" r="1.8"/><path d="M21 15.5l-5-5-9.5 9"/>', // Photos
  8: '<path d="M4 5h13v14H6a2 2 0 0 1-2-2z"/><path d="M17 9h3v8a2 2 0 0 1-2 2M7.5 9h6M7.5 12.5h6M7.5 16h3.5"/>', // Herald
  9: '<path d="M3.5 5h6A2.5 2.5 0 0 1 12 7.5V20a2 2 0 0 0-2-2H3.5zM20.5 5h-6A2.5 2.5 0 0 0 12 7.5V20a2 2 0 0 1 2-2h6.5z"/>', // Library
  10: '<path d="M3 5h12v8H7.5L3 16.5z"/><path d="M18 9h3v10.5L17 16H9.5v-3"/>', // Rooms
  11: '<rect x="3" y="5" width="18" height="14" rx="2.5"/><path d="M10.25 9.25l4.5 2.75-4.5 2.75z"/>', // Ivy
  12: '<path d="M3 9l9-5 9 5M5.5 9.5v8M10 9.5v8M14 9.5v8M18.5 9.5v8M3 20h18"/>', // Plaza
  13: '<path d="M12 4v16M8 20h8M5 7.5h14M5 7.5L2.5 13a2.5 2.5 0 0 0 5 0zM19 7.5L16.5 13a2.5 2.5 0 0 0 5 0z"/>', // Table
  14: '<path d="M3 13c3-1.2 6-1.2 9 .8 3-2 6-2 9-.8V20c-3-1.2-6-1.2-9 .8-3-2-6-2-9-.8z"/><path d="M12 13.8v7"/><path d="M8 3h8a1.5 1.5 0 0 1 1.5 1.5v3A1.5 1.5 0 0 1 16 9h-3l-2 2V9H8a1.5 1.5 0 0 1-1.5-1.5v-3A1.5 1.5 0 0 1 8 3z"/>', // Commons: talk over an open book
  15: '<path d="M5 8h14l-1.2 12H6.2z"/><path d="M9 10V7a3 3 0 0 1 6 0v3"/>', // Shops
  16: '<rect x="2.5" y="6" width="13.5" height="12" rx="2"/><path d="M16 10.5l5.5-3v9l-5.5-3"/>', // Meetings
  17: '<path d="M12 3l8.5 4.75v8.5L12 21l-8.5-4.75v-8.5z"/><path d="M3.5 7.75L12 12.5l8.5-4.75M12 12.5V21"/>', // Forge
  18: '<path d="M14.7 3.8a4.5 4.5 0 0 0-4.6 6.1L3.6 16.4a2 2 0 0 0 2.8 2.8l6.5-6.5a4.5 4.5 0 0 0 6.1-4.6l-2.6 2.6-2.9-.7-.7-2.9z"/>', // Workbench
  19: '<circle cx="12" cy="12" r="9"/><path d="M10 7v10M13 7v1.5M13 15.5V17M9 8.5h4.2a1.75 1.75 0 0 1 0 3.5H9h4.7a1.75 1.75 0 0 1 0 3.5H9"/>', // Bank
  20: '<path d="M9 18V5.5l11-2V16"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="17.5" cy="16" r="2.5"/>', // Harp
  21: '<rect x="3" y="4" width="18" height="7" rx="1.5"/><rect x="3" y="13" width="18" height="7" rx="1.5"/><path d="M7 7.5h.01M7 16.5h.01M11 7.5h6M11 16.5h6"/>', // Fair
  22: '<path d="M11 3l1.7 5.3L18 10l-5.3 1.7L11 17l-1.7-5.3L4 10l5.3-1.7z"/><path d="M18.5 15.5l.7 2.3 2.3.7-2.3.7-.7 2.3-.7-2.3-2.3-.7 2.3-.7z"/>', // Dù
  23: '<circle cx="12" cy="12" r="9"/><path d="M15.8 8.2l-2.3 5.3-5.3 2.3 2.3-5.3z"/>', // Field
  24: '<path d="M7 3.5h7l4 4v13H7z"/><path d="M14 3.5v4h4M9.5 12h6M9.5 15h6M9.5 18h4"/>', // Office
  25: '<circle cx="12" cy="12" r="1.8"/><path d="M8.6 8.6a4.8 4.8 0 0 0 0 6.8M15.4 8.6a4.8 4.8 0 0 1 0 6.8M5.7 5.7a8.9 8.9 0 0 0 0 12.6M18.3 5.7a8.9 8.9 0 0 1 0 12.6"/>', // Beacon
  26: '<circle cx="12" cy="13" r="7"/><path d="M12 9.5V13l2.3 2.3M5 4.5L2.5 7M19 4.5L21.5 7"/>', // Wake
  27: '<path d="M12 3l8 3v6c0 4.8-3.4 8-8 9-4.6-1-8-4.2-8-9V6z"/><circle cx="12" cy="11.5" r="2.5"/>', // Sentry
  28: '<path d="M3.5 11L20.5 3.5 13 20.5l-2-7.5z"/>', // Road
  29: '<path d="M12 20s-8-5-8-11a4.5 4.5 0 0 1 8-2.8A4.5 4.5 0 0 1 20 9c0 6-8 11-8 11z"/>', // Meet
  30: '<rect x="4" y="4" width="6.5" height="6.5" rx="1.6"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.6"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.6"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.6"/>', // All Apps
  31: '<rect x="3" y="4" width="18" height="16" rx="1.5"/><path d="M3 9.33h18M3 14.66h18M9 4v5.33M15 9.33v5.33M9 14.66V20"/>', // Wall
  32: '<path d="M3 6.5A2.5 2.5 0 0 1 5.5 4h3.8l2.2 2.2h7A2.5 2.5 0 0 1 21 8.7v8.8a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5z"/>', // Files
  33: '<circle cx="12" cy="8" r="3.5"/><path d="M5 20c0-3.9 3.1-6.5 7-6.5s7 2.6 7 6.5"/>', // Centre
};

/* Shell glyphs (menu, theme, window) in the same hand. */
const UI_ICONS = {
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.6 2.4 2.6 14.6 0 17M12 3.5c-2.6 2.4-2.6 14.6 0 17"/>',
  camera: '<path d="M4 8h3l1.6-2h6.8L17 8h3v10H4z"/><circle cx="12" cy="13" r="3.2"/>',
  shield: '<path d="M12 3.5l7 2.6v5.4c0 4.4-3 7.6-7 9-4-1.4-7-4.6-7-9V6.1z"/><path d="M9 12l2 2 4-4"/>',
  gift: '<path d="M4 10h16v3H4zM5.5 13h13v7h-13zM12 10v10"/><path d="M12 10c-1.6-3.6-5.4-3.4-4.6-1 .4 1 2.4 1 4.6 1zm0 0c1.6-3.6 5.4-3.4 4.6-1-.4 1-2.4 1-4.6 1z"/>',
  doc: '<path d="M7 3.5h7l4 4v13H7z"/><path d="M14 3.5v4h4M9.5 12h6M9.5 15h6M9.5 18h4"/>',
  grid: '<rect x="4" y="4.5" width="16" height="15" rx="1.5"/><path d="M4 9.5h16M4 14.5h16M9.5 4.5v15M15 4.5v15"/>',
  slides: '<rect x="3.5" y="5" width="17" height="11" rx="1.5"/><path d="M12 16v3.5M8.5 19.5h7M8 9.5h8M8 12.5h5"/>',
  note: '<path d="M5 4.5h14v10l-5 5H5z"/><path d="M14 19.5v-5h5M8 8.5h8M8 11.5h6"/>',
  calendar: '<rect x="4" y="5.5" width="16" height="14" rx="1.5"/><path d="M4 9.5h16M8.5 3.5v4M15.5 3.5v4M8 13h2M11 13h2M14 13h2M8 16h2M11 16h2"/>',
  menu: '<path d="M4 7h16M4 12h16M4 17h16"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2"/>',
  bell: '<path d="M6 16v-5a6 6 0 0 1 12 0v5l1.6 2H4.4z"/><path d="M10 20.5a2.2 2.2 0 0 0 4 0"/>',
  home: '<path d="M3.5 11L12 4l8.5 7"/><path d="M6 9.5V20h12V9.5"/>',
  moon: '<path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
  fullscreen: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  minimize: '<path d="M5 12h14"/>',
  close: '<path d="M6 6l12 12M18 6L6 18"/>',
  power: '<path d="M12 3v8"/><path d="M6.3 6.3a8 8 0 1 0 11.4 0"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-2.9 1.2V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-2.9-1.2l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1A1.7 1.7 0 0 0 3 15.1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.2-2.9l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1A1.7 1.7 0 0 0 10 4.2V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 2.9 1.2l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0 1.2 2.9h.1a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  list: '<path d="M9 6h11M9 12h11M9 18h11M4.5 6h.01M4.5 12h.01M4.5 18h.01"/>',
  people: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20c0-3.6 2.9-6 6.5-6s6.5 2.4 6.5 6"/><path d="M16 4.6a3.5 3.5 0 0 1 0 6.8M18 14.3c2 .6 3.5 2.6 3.5 5.7"/>',
  tv: '<rect x="3" y="5" width="18" height="12" rx="2"/><path d="M8 21h8M12 17v4"/>',
  computer: '<rect x="3" y="4" width="18" height="12" rx="2"/><path d="M8 20h8M12 16v4"/>',
  arrange: '<path d="M12 3l8.5 4.75v8.5L12 21l-8.5-4.75v-8.5z"/><circle cx="12" cy="12" r="2.5"/>',
  back: '<path d="M15 5l-7 7 7 7"/>',
  send: '<path d="M4 12l16-8-6 16-2.5-6.5z"/>',
  mic: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>',
  timer: '<circle cx="12" cy="13.5" r="7.5"/><path d="M12 10v3.5l2.3 1.6M9.5 2.5h5"/>',
  attach: '<path d="M20 11.5l-8 8a5 5 0 0 1-7-7l8.5-8.5a3.3 3.3 0 0 1 4.7 4.7L9.7 17.2a1.7 1.7 0 0 1-2.4-2.4l7.6-7.6"/>',
};

function spaceIconSvg(n, size) {
  const body = SPACE_ICONS[n] || SPACE_ICONS[30];
  const s = size || 24;
  return `<svg class="mk-icon" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

function uiIconSvg(name, size) {
  const body = UI_ICONS[name] || "";
  const s = size || 20;
  return `<svg class="mk-icon" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

if (typeof window !== "undefined") {
  window.MacksieIcons = { SPACE_ICONS, UI_ICONS, spaceIconSvg, uiIconSvg };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { SPACE_ICONS, UI_ICONS, spaceIconSvg, uiIconSvg };
}

/* One plain sentence per space for the home (law: a stranger gets it
 * in five seconds). The Modules list keeps the longer lines. */
const SPACE_BLURBS = {
  1: "Message one person, with text and voice notes.",
  2: "Your own email inbox.",
  3: "Games, from Macksie Kart to the classics.",
  4: "Browse the web and the boards.",
  5: "Offer and ask for time, talent and treasure.",
  6: "Invite your people in.",
  7: "Your photos and albums.",
  8: "News and writing from the people here.",
  9: "Free books, sounds and films to keep.",
  10: "Hang out and talk in chat rooms.",
  11: "Videos to watch and share.",
  12: "The town square. Post and talk in the open.",
  13: "The Round Table: cases and the public ledger.",
  14: "Read, learn and share what you know.",
  15: "Members' shops, newest first.",
  16: "Calls and meetings. Never recorded.",
  17: "Get software and apps.",
  18: "The things you make.",
  19: "Bitcoin tips and your money, in plain sight.",
  20: "Music and podcasts.",
  21: "Trade storage and computer time.",
  22: "Dù, the Macksie Fairy, lives here.",
  23: "A GPS game played outside. On your phone.",
  24: "Documents, sheets, slides, notes and your calendar.",
  25: "This device on the Macksie network.",
  26: "Wakes a sleeping device when someone calls.",
  27: "Your security cameras.",
  28: "Maps and directions. On your phone.",
  29: "Meet someone new, one yes at a time.",
  30: "Every app on this computer.",
  31: "Kits to hang in your spaces.",
  32: "Your files and folders.",
  33: "You: your page, your people and your devices.",
};
if (typeof window !== "undefined") window.MacksieIcons.SPACE_BLURBS = SPACE_BLURBS;
if (typeof module !== "undefined" && module.exports) module.exports.SPACE_BLURBS = SPACE_BLURBS;

(() => {
  const wards = new Set(['manor','plaza','herald','portrait','court','guild','vault','sanctuary','beacon','harp','ivy','treasury','patronage','faire','melee','sentinel','chronicle','forge']);
  const host = location.hostname.toLowerCase();
  const ward = host.endsWith('.macksie.com') ? host.slice(0, -'.macksie.com'.length) : '';
  if (wards.has(ward) && (location.pathname === '/' || location.pathname === '/index.html')) {
    location.replace(`/wards/${ward}/`);
    return;
  }
  document.querySelectorAll('[data-menu-toggle]').forEach((button) => {
    button.addEventListener('click', () => {
      const nav = document.getElementById('main-nav');
      if (!nav) return;
      const open = nav.classList.toggle('is-open');
      button.setAttribute('aria-expanded', String(open));
    });
  });
})();

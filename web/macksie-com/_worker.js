const WARDS = new Set([
  'manor', 'plaza', 'herald', 'portrait', 'vault', 'sanctuary', 'beacon',
  'harp', 'ivy', 'treasury', 'patronage', 'faire', 'guild', 'melee',
  'sentinel', 'chronicle', 'forge', 'court',
]);

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const suffix = '.macksie.com';
    const hostname = url.hostname.toLowerCase();
    const ward = hostname.endsWith(suffix) ? hostname.slice(0, -suffix.length) : '';

    if (WARDS.has(ward) && (url.pathname === '/' || url.pathname === '/index.html')) {
      url.pathname = `/wards/${ward}/`;
      return env.ASSETS.fetch(new Request(url, request));
    }

    return env.ASSETS.fetch(request);
  },
};

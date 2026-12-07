'use strict';
/* DKIM signing (RFC 6376, rsa-sha256, relaxed/simple) — zero dependencies.
   Signs outbound mail when configured; see docs/MAIL-REAL.md for the DNS side.
   Secrets never leave the server: key comes from a mode-0600 file or env. */
const fs = require('node:fs');
const crypto = require('node:crypto');

function loadDkimConfig() {
  const domain = (process.env.DKIM_DOMAIN || '').trim().toLowerCase();
  const selector = (process.env.DKIM_SELECTOR || '').trim().toLowerCase();
  let keyPem = (process.env.DKIM_KEY || '').replace(/\\n/g, '\n');
  const keyFile = (process.env.DKIM_KEY_FILE || '').trim();
  if (!keyPem && keyFile) {
    try { keyPem = fs.readFileSync(keyFile, 'utf8'); } catch { keyPem = ''; }
  }
  if (!domain || !selector || !keyPem || !keyPem.includes('PRIVATE KEY')) return null;
  return { domain, selector, keyPem };
}

// relaxed header canonicalization for the signed header set
function relaxedHeader(name, value) {
  const unfolded = String(value).replace(/\r\n(?=[ \t])/g, ' ');
  return name.toLowerCase().trim() + ':' + unfolded.replace(/[ \t]+/g, ' ').trim();
}
// simple body canonicalization: CRLF line endings, ignore trailing empty lines
function simpleBody(body) {
  const lines = String(body).replace(/\r\n/g, '\n').replace(/\r/g, '\n').split('\n');
  while (lines.length && lines[lines.length - 1] === '') lines.pop();
  return lines.join('\r\n') + '\r\n';
}

function dkimSign({ headers, body, domain, selector, keyPem }) {
  // headers: [{name, value}] in send order; signs from/to/subject/message-id/date
  const signNames = ['from', 'to', 'subject', 'message-id', 'date'];
  const byName = {};
  for (const h of headers) {
    const n = h.name.toLowerCase();
    if (signNames.includes(n) && byName[n] === undefined) byName[n] = h.value;
  }
  for (const n of signNames) if (byName[n] === undefined) byName[n] = '';
  const bh = crypto.createHash('sha256').update(simpleBody(body)).digest('base64');
  const hList = signNames.join(':');
  const sigCore = `v=1; a=rsa-sha256; c=relaxed/simple; d=${domain}; s=${selector}; t=${Math.floor(Date.now() / 1000)}; bh=${bh}; h=${hList}; b=`;
  let signing = '';
  for (const n of signNames) signing += relaxedHeader(n, byName[n]) + '\r\n';
  signing += relaxedHeader('dkim-signature', sigCore);
  const signer = crypto.createSign('RSA-SHA256');
  signer.update(signing);
  const b = signer.sign(keyPem, 'base64');
  // fold at 75 chars per RFC 5322
  const full = 'DKIM-Signature: ' + sigCore + b;
  return full.replace(/(.{75})/g, '$1\r\n ');
}

function dkimDnsRecord({ domain, selector, publicKeyPem }) {
  const key = crypto.createPublicKey(publicKeyPem);
  const der = key.export({ type: 'spki', format: 'der' });
  const b64 = der.toString('base64');
  return { owner: `${selector}._domainkey.${domain}`, type: 'TXT', value: `v=DKIM1; k=rsa; p=${b64}` };
}

module.exports = { loadDkimConfig, dkimSign, dkimDnsRecord, relaxedHeader, simpleBody };

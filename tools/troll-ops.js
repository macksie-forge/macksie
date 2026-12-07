'use strict';
/* Minimal operator CLI for the Troll Gate held list — the founder is the
   operator for now. The keepers' queue page (/the-keepers) is the richer
   view; this is the no-browser fallback that reads the same store.

   Usage (MACKSIE_DATA_DIR points at the entrance data dir):
     node tools/troll-ops.js list            held posts + reported posts
     node tools/troll-ops.js restore <id>    held post returns to the board, reports cleared
     node tools/troll-ops.js remove <id>     post rejected (gone from public, kept in the record)
     node tools/troll-ops.js claims          the Granted Bridge claims and their states
     node tools/troll-ops.js claim-resolve <id>   mark a claim redeemed (after the Core's
                                             `accounts claims` ledger shows it spent)
     node tools/troll-ops.js claim-revoke <id>    take a minted claim back before it is spent

   The entrance loads the store per request, so CLI edits are safe while
   the server runs. */
const path = require('node:path');
const trolls = require('../trolls.js');
const ctx = { dataDir: process.env.MACKSIE_DATA_DIR || path.join(__dirname, '..', 'data') };
const store = trolls.loadStore(ctx);
const [cmd, id] = process.argv.slice(2);
if (cmd === 'list') {
  const held = store.posts.filter((p) => p.status === 'held');
  const reported = store.posts.filter((p) => p.status === 'visible' && (p.reports || []).length);
  console.log(`HELD (${held.length})`);
  for (const p of held) console.log(`  ${p.id}  ${p.name}: ${JSON.stringify(p.text)}  reports: ${p.reports.map((r) => r.reason).join(', ')}`);
  console.log(`REPORTED, STILL VISIBLE (${reported.length})`);
  for (const p of reported) console.log(`  ${p.id}  ${p.name}: ${JSON.stringify(p.text)}  reports: ${p.reports.map((r) => r.reason).join(', ')}`);
} else if (cmd === 'claims') {
  const claims = trolls.loadClaims(ctx);
  console.log(`CLAIMS (${claims.claims.length})`);
  for (const c of claims.claims) console.log(`  ${c.id}  ${c.mask}  standing ${c.standing}  by ${c.by}  ${c.status}  fades ${c.expiresAt}${c.revealedAt ? '  shown' : ''}`);
} else if (cmd === 'claim-resolve' || cmd === 'claim-revoke') {
  const claims = trolls.loadClaims(ctx);
  const c = claims.claims.find((x) => x.id === id);
  if (!c) { console.error('No such claim.'); process.exit(1); }
  if (c.status !== 'minted') { console.error(`That claim is ${c.status}; it cannot change here.`); process.exit(1); }
  if (cmd === 'claim-resolve') { c.status = 'redeemed'; c.resolvedAt = new Date().toISOString(); c.resolvedBy = 'operator-cli'; }
  else { c.status = 'revoked'; c.revokedAt = new Date().toISOString(); c.revokedBy = 'operator-cli'; }
  trolls.saveClaims(ctx, claims);
  console.log(`${c.id} → ${c.status}`);
} else if (cmd === 'restore' || cmd === 'remove') {
  const post = store.posts.find((p) => p.id === id);
  if (!post) { console.error('No such post.'); process.exit(1); }
  if (cmd === 'restore') { post.status = 'visible'; post.reports = []; }
  else { post.status = 'rejected'; post.rejectedBy = 'operator-cli'; post.rejectedAt = new Date().toISOString(); }
  trolls.saveStore(ctx, store);
  console.log(`${post.id} → ${post.status}`);
} else {
  console.log('Usage: node tools/troll-ops.js list | restore <id> | remove <id> | claims | claim-resolve <id> | claim-revoke <id>');
}

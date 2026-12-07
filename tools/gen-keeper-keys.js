'use strict';
/* Generates the two founder approver keys for the Troll Gate keepers'
   queue (knight + dame). RUN THIS ONCE, AT DEPLOY, BY THE OPERATOR.

   It prints each plaintext key exactly once — file them in the passwords
   folder (one for knight, one for dame) — and prints the two environment
   lines carrying only the SHA-256 hashes, which is all the entrance ever
   stores. If a key is lost, run again and replace BOTH env hashes; old
   keeper sessions die with the store rotation, by design. */
const crypto = require('node:crypto');
const newKey = () => crypto.randomBytes(24).toString('base64url');
const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const knight = newKey();
const dame = newKey();
console.log('FOUNDER APPROVER KEYS — file these in the passwords folder, show them nowhere else:');
console.log(`  knight: ${knight}`);
console.log(`  dame:   ${dame}`);
console.log('');
console.log('Entrance environment (hashes only — safe for the service unit):');
console.log(`MACKSIE_KEEPER_KNIGHT_SHA256=${sha256(knight)}`);
console.log(`MACKSIE_KEEPER_DAME_SHA256=${sha256(dame)}`);

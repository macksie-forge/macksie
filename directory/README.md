# Macksie Directory

The Directory is replaceable rendezvous infrastructure. It stores public
identity keys and currently reachable, identity-signed Core endpoints. It does
not store Kin relationships, private messages, grants, content, or recovery
material.

Production registration is fail-closed. Set `DIRECTORY_IDENTITY_KEYS_PATH` to
a JSON object mapping each approved canonical identity to its Base64 Ed25519
public key:

```json
{
  "maxwell.macksie.com": "BASE64_PUBLIC_KEY"
}
```

The file contains public keys, not secrets. A new identity must be deliberately
provisioned before its first registration. Afterward, every device uses that
same identity key until Kin defines and implements an explicit signed device-key
delegation protocol. This prevents an attacker from claiming a protected name
by inventing a new device ID.

`DIRECTORY_ALLOW_TOFU=1` permits first-claim registration only for disposable,
isolated development labs. Never enable it on a public Directory.

The process serves HTTP internally. `compose.yaml` binds it only to host
loopback; place an HTTPS reverse proxy in front of it. Core refuses a remote
plaintext Directory URL.

The built-in limiter keys requests by the socket peer address. A reverse proxy
therefore needs its own public-edge rate limits; the Directory deliberately
does not trust an unauthenticated `X-Forwarded-For` header. Keep the container
loopback-only so clients cannot bypass that edge policy. The current bind-mount
deployment also runs the container as root to preserve existing data ownership;
moving to a non-root image requires an explicit, backed-up ownership migration.

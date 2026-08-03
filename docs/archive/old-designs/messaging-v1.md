# Macksie Signed Messaging v1

The first Macksie client can:

1. Create a permanent device ID and Ed25519 signing key.
2. Pair with Macksie Core using a one-time challenge.
3. Sign a message with its private device key.
4. Submit the signed message to Macksie Core.
5. Have Core verify the sender against its trusted-device list.
6. Store and retrieve the accepted message.

## API

- `POST /api/v1/messages`
- `GET /api/v1/messages`

Private signing keys never leave their originating device.

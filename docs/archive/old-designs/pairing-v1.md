# Macksie Pairing Protocol v1

Macksie Pairing v1 connects a new device to an existing Macksie identity.

1. The existing node creates a five-minute one-time code.
2. The joining device retrieves a random challenge.
3. The joining device signs its device information and the challenge.
4. Macksie Core verifies the Ed25519 signature.
5. The public device record is added to the trusted-device list.
6. The pairing session is immediately invalidated.

## API

- `POST /api/v1/pairing/start`
- `GET /api/v1/pairing/challenge/{code}`
- `POST /api/v1/pairing/approve`
- `GET /api/v1/trusted-devices`

Private signing keys are never transmitted.

# Node Offline and Address-Not-Found Pages

**Status: DESIGN ONLY** — No ingress layer or offline pages exist yet. This
document specifies how the Macksie ingress layer responds to requests based on
the address registry state of the target hostname.

---

## Overview

When a request arrives at `*.macksie.com`, the ingress layer queries the
address registry and responds based on the registration state:

| Registry State | HTTP Status | Response |
|----------------|-------------|----------|
| `ACTIVE_ONLINE` | 200 (proxied) | Proxy to live node, return node's response |
| `ACTIVE_OFFLINE` | 503 | "NODE OFFLINE" page |
| `RESERVED` (not yet activated) | 404 | "ADDRESS NOT FOUND" page |
| Never registered | 404 | "ADDRESS NOT FOUND" page |
| Unauthorized node | 503 | Generic unavailable response |
| `SUSPENDED` | 503 | Neutral unavailable response |
| `REVOKED` | 503 | Neutral unavailable response |

---

## Registered and Online

When the registry reports `ACTIVE_ONLINE`:

1. **Verify node crypto** — the ingress layer checks the node's TLS certificate
   or public key fingerprint against the registry's signed authorization.
2. **Verify authorization** — the signed hostname grant must be valid,
   unexpired, and signed by the registered identity key.
3. **Proxy to live node** — the request is forwarded to the node's LAN or
   tunnel endpoint.
4. **Return the node's response** — the ingress layer passes through the
   node's response verbatim (headers, body, status code).
5. **Never serve a central copy** — the ingress layer does not cache, modify,
   or substitute the node's response. If the node returns an error, the client
   sees the node's error, not a generic ingress error.

This ensures that the live node is always the authoritative source of its own
content. The ingress layer is a transparent relay with crypto verification,
not a content server.

---

## Registered and Offline

When the registry reports `ACTIVE_OFFLINE` (node was registered and verified
but is currently unreachable):

**HTTP Status:** `503 Service Unavailable`

**Required Headers:**

```
Cache-Control: no-store, no-cache, must-revalidate
Pragma: no-cache
Expires: 0
Retry-After: 60
```

**Page Content:**

```
MACKSIE

NODE OFFLINE

This personal node is not currently connected.
```

### What the Offline Page Must NOT Include

The offline page must be completely generic. It must not reveal anything about
the node, its owner, or its infrastructure:

| Forbidden Content | Why |
|-------------------|-----|
| Cached profile content | The owner's data is private; offline means unavailable |
| Owner identity or display name | Reveals who operates the node |
| Home IP address | Reveals physical infrastructure location |
| Physical host information | Reveals hardware or hosting provider |
| Disconnect reason | Reveals operational details (power loss, network failure, etc.) |
| Last-seen timestamps | Reveals availability patterns and usage habits |
| Protected-account status | Sanctuary policy is never exposed publicly |
| Personal assets (photos, files) | Content stays on the node |
| Service worker registration | No client-side caching of offline state |
| Redirect to marketing site | The offline page is not a funnel |
| Analytics or tracking scripts | No surveillance on error pages |
| Social media links | No cross-site identity correlation |

---

## Never Registered

When the hostname has never been registered in the address registry (or the
reservation has expired):

**HTTP Status:** `404 Not Found`

**Required Headers:**

```
Cache-Control: no-store, no-cache, must-revalidate
Pragma: no-cache
Expires: 0
```

**Page Content:**

```
MACKSIE

ADDRESS NOT FOUND

No Macksie address exists here.
```

The 404 response is identical in structure and privacy properties to the 503
response. It reveals nothing about which addresses are or are not registered
beyond the binary fact of this particular lookup.

---

## Unauthorized Node

If a node presents itself at the ingress but its cryptographic identity does
not match the registry's signed authorization:

1. **Never proxy** — the ingress layer does not forward the request.
2. **Generic unavailable response** — return the same 503 page as the offline
   case. Do not reveal that a node exists but failed verification.
3. **Record failure privately** — log the mismatch in the ingress layer's
   private audit log for security monitoring.
4. **No security details public** — the response must not include the
   expected key fingerprint, the presented key fingerprint, the nature of
   the mismatch, or any diagnostic information.

This prevents an attacker from learning whether a hostname is registered
to a different node or whether the authorization has been rotated.

---

## Suspended or Revoked

When the registry reports `SUSPENDED` or `REVOKED`:

**HTTP Status:** `503 Service Unavailable`

**Response:** A neutral unavailable page — the same generic structure as
the offline page, but with different body text:

```
MACKSIE

UNAVAILABLE

This address is not currently available.
```

**Do not reveal the cause.** The response must not indicate whether the
address was suspended by an administrator, revoked by the owner, revoked
due to a security event, or retired. All causes produce the same neutral
response.

---

## HTML Mockups

### Node Offline Page (503)

```html
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="robots" content="noindex, nofollow">
  <title>Node Offline — Macksie</title>
  <style>
    body {
      font-family: system-ui, -apple-system, sans-serif;
      background: #0a0a0a;
      color: #e0e0e0;
      display: flex;
      align-items: center;
      justify-content: center;
      min-height: 100vh;
      margin: 0;
      text-align: center;
    }
    .container {
      max-width: 480px;
      padding: 2rem;
    }
    .brand {
      font-size: 1.25rem;
      font-weight: 600;
      letter-spacing: 0.15em;
      text-transform: uppercase;
      color: #888;
      margin-bottom: 2rem;
    }
    .status {
      font-size: 1.75rem;
      font-weight: 700;
      margin-bottom: 1rem;
    }
    .message {
      font-size: 1rem;
      color: #999;
      line-height: 1.6;
    }
  </style>
</head>
<body>
  <div class="container">
    <div class="brand">Macksie</div>
    <div class="status">Node Offline</div>
    <p class="message">This personal node is not currently connected.</p>
  </div>
</body>
</html>
```

### Address Not Found Page (404)

```html
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="robots" content="noindex, nofollow">
  <title>Address Not Found — Macksie</title>
  <style>
    body {
      font-family: system-ui, -apple-system, sans-serif;
      background: #0a0a0a;
      color: #e0e0e0;
      display: flex;
      align-items: center;
      justify-content: center;
      min-height: 100vh;
      margin: 0;
      text-align: center;
    }
    .container {
      max-width: 480px;
      padding: 2rem;
    }
    .brand {
      font-size: 1.25rem;
      font-weight: 600;
      letter-spacing: 0.15em;
      text-transform: uppercase;
      color: #888;
      margin-bottom: 2rem;
    }
    .status {
      font-size: 1.75rem;
      font-weight: 700;
      margin-bottom: 1rem;
    }
    .message {
      font-size: 1rem;
      color: #999;
      line-height: 1.6;
    }
  </style>
</head>
<body>
  <div class="container">
    <div class="brand">Macksie</div>
    <div class="status">Address Not Found</div>
    <p class="message">No Macksie address exists here.</p>
  </div>
</body>
</html>
```

### Unavailable Page (503 — Suspended/Revoked)

```html
<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="robots" content="noindex, nofollow">
  <title>Unavailable — Macksie</title>
  <style>
    body {
      font-family: system-ui, -apple-system, sans-serif;
      background: #0a0a0a;
      color: #e0e0e0;
      display: flex;
      align-items: center;
      justify-content: center;
      min-height: 100vh;
      margin: 0;
      text-align: center;
    }
    .container {
      max-width: 480px;
      padding: 2rem;
    }
    .brand {
      font-size: 1.25rem;
      font-weight: 600;
      letter-spacing: 0.15em;
      text-transform: uppercase;
      color: #888;
      margin-bottom: 2rem;
    }
    .status {
      font-size: 1.75rem;
      font-weight: 700;
      margin-bottom: 1rem;
    }
    .message {
      font-size: 1rem;
      color: #999;
      line-height: 1.6;
    }
  </style>
</head>
<body>
  <div class="container">
    <div class="brand">Macksie</div>
    <div class="status">Unavailable</div>
    <p class="message">This address is not currently available.</p>
  </div>
</body>
</html>
```

---

## Design Principles

1. **Honest state.** The pages tell the truth: the node is offline, the
   address does not exist, or the address is unavailable. They never pretend
   a node is online when it is not.

2. **Minimum information.** Error pages reveal the minimum needed to understand
   the situation. No metadata, no timestamps, no diagnostic details.

3. **No caching.** `Cache-Control: no-store` ensures that browsers and
   intermediate caches do not retain stale offline pages. When a node comes
   back online, the next request reaches the live node immediately.

4. **No surveillance.** Error pages contain no analytics, tracking pixels,
   service workers, or third-party scripts. They are static HTML with
   inline styles.

5. **Uniform responses.** Unauthorized, suspended, and revoked addresses all
   produce the same neutral response. An external observer cannot distinguish
   between "never registered," "temporarily offline," and "permanently
   unavailable" beyond the HTTP status code (404 vs. 503).

---

## Implementation Notes

- The ingress layer renders these pages directly — they are not proxied to
  any backend service.
- Pages should be served as static HTML with inline CSS for maximum
  reliability and minimum latency.
- The `Retry-After: 60` header on 503 responses is a suggestion to clients;
  the actual reconnection time depends on when the node comes back online.
- The `noindex, nofollow` robots directive prevents search engines from
  indexing error pages.

---

*Last updated: 2026-08-02 · Status: DESIGN ONLY*

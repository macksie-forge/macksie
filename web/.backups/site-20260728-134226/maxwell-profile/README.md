# Maxwell's Macksie Profile

Public frontend for `maxwell.macksie.com`.

This is intentionally separate from the future private profile backend.

## Current architecture

- Static public HTML, CSS and JavaScript
- Editable public data in `site/profile.json`
- Nginx container on server port `8095`
- No WordPress
- No analytics or third-party assets

## Future backend

The frontend will later load the same profile shape from a dedicated
Macksie profile API. Private editing and administration will remain on
a separate authenticated interface.

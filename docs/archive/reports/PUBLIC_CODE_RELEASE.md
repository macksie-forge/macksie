# Publishing Macksie source

Macksie is intended to be developed in public. Public source and private node
state are different trust domains: publishing code must never publish the
people, credentials, conversations, media, or infrastructure operated by that
code.

## First-public-release gate

Do not push the existing repository to a public remote until all of these are
complete:

- Scan every Git object and ref for credentials, private keys, tokens, private
  hostnames, personal messages, uploaded media, databases, and `.env` files.
- Review commit author names and email addresses for intentional publication.
- Review licenses for source, fonts, images, icons, and copied dependencies.
- Remove generated binaries and build directories from public history.
- Verify that fixtures, screenshots, logs, and documentation contain no real
  private data.
- Run tests from a clean checkout of the exact public candidate.
- Enable a pre-commit or pre-receive secret check before accepting public
  contributions.
- Publish a security policy, contribution guide, code of conduct, license, and
  private vulnerability-reporting address.

The current local history contains old Rust build output under `core/target/`.
Those binaries account for most of the packed repository size. They are not
tracked at `HEAD`, and the strengthened `.gitignore` prevents new build output,
but old objects remain in history.

The safest first publication is a reviewed snapshot with new public history.
Keep the existing private history as an internal archive. This avoids a
destructive rewrite of the working repository and avoids publishing historical
objects that are irrelevant to outside contributors. Later commits can be made
directly in public.

## Repository boundary

Public:

- Product source code and tests
- Protocol specifications and architecture documentation
- Reproducible development and deployment examples using placeholders
- Public roadmaps, issues, releases, and contributor documentation

Never public:

- `.env` files or service credentials
- Identity or encryption private keys
- Forgejo runtime configuration containing generated secrets
- Node databases, backups, logs, or runtime state
- Private messages, contact graphs, family photos, or uploaded media
- Internal recovery material or unreviewed production configuration

If a secret ever enters public Git history, revoke or rotate it first. Removing
the commit later cannot remove copies already cloned by other people.

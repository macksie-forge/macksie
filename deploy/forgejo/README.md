# Macksie Git

Macksie Git is the first hosted-code module for the Macksie network. Forgejo
runs as an attached service; it is not the identity root or canonical owner of
a person's Macksie node.

Public routes:

- `https://macksie.com/git` redirects to the isolated forge origin.
- `https://git.macksie.com` hosts the initial shared forge.
- `https://maxwell.macksie.com/git` redirects to Maxwell's forge profile.

The redirect design preserves stable Macksie-facing addresses without serving
user-controlled repository content on the same browser origin as profiles or
the main application.

## Initial safety posture

- Public browsing and registration are enabled.
- Registration uses Forgejo's local image CAPTCHA.
- New repositories default to private; owners can deliberately make them
  public.
- Accounts may create up to five repositories and have a 1 GiB soft quota.
- Actions, packages, webhooks, Git hooks, repository migration, browser file
  uploads, and SSH Git access are disabled.
- Git over HTTPS remains available.
- Email verification is pending a dedicated Macksie SMTP service. Do not
  describe registration as email-verified until that exists.

The public username policy is 3–20 lowercase ASCII letters, digits, or single
hyphens, beginning and ending with a letter or digit. Forgejo does not enforce
Macksie's 20-character DNS-label policy by itself; the Macksie identity
registration layer must enforce it before forge accounts and personal
subdomains are automatically linked.

## Deployment

The deployment script copies this directory to the server, starts Forgejo, and
creates the initial `maxwell` administrator if one does not exist. Its
one-time password is written only to a mode-0600 file on the server and is
never stored in Git or printed by the script.

`app.ini` in this directory is a non-secret first-boot template. The deployed
runtime copy lives inside `data/gitea/conf/`, where Forgejo may persist
generated values. Later template changes must be deliberately merged into the
runtime file; redeployment does not overwrite it.

DNS and TLS are intentionally managed outside the container. Before making the
forge public:

1. Point `git.macksie.com` to the public Macksie server.
2. Add an HTTPS proxy host for `git.macksie.com` to server port `8097`.
3. Add exact redirects for `/git` on `macksie.com` and
   `maxwell.macksie.com`.

The current server uses Nginx Proxy Manager. Its database owns the proxy-host
and certificate records; `scripts/render-forgejo-proxy.sh` renders the
corresponding Nginx configuration after those records exist. The script is
specific to the current host IDs and validates the complete Nginx
configuration before reloading it.

The founder names `maxwell` and `scarlett` are reserved during deployment.
Scarlett's initial account is restricted, private, email-private, and
activity-private until Maxwell deliberately changes those protections.

Back up `data/` as one unit. A useful backup must contain the database,
repositories, generated secrets, avatars, and attachments, even when some
features are disabled.

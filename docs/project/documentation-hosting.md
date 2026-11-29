# Documentation hosting

PRisk's MkDocs site is published as static assets on Cloudflare Workers at
<https://wearelunatic.com/prisk/>. The source remains in `docs/`, and
`mkdocs.yml` defines that address as the canonical `site_url`.

## Before the first tagged deployment

1. Make sure `wearelunatic.com` is an active Cloudflare zone with a **proxied**
   DNS record for the apex hostname. Check the existing site and any Worker
   routes on the zone: the documentation Worker will take precedence at
   `/prisk` and `/prisk/*`, but must not replace the site at `/` or other paths.
   A Worker custom domain for the entire hostname would be too broad.
2. Protect `v*` tags with an active GitHub tag ruleset that restricts who can
   create them and prevents untrusted updates and deletions. The repository
   currently has a `main` branch ruleset but no tag ruleset. A tag workflow
   uses the workflow file at the tagged commit: someone who can create a tag
   from an unreviewed commit could remove the in-workflow main-ancestry check
   and access deployment secrets. That check is defense in depth, **not** a
   replacement for tag protection. Ensure the ruleset still allows the trusted
   Release Please automation to create release tags; if it does not, arrange
   an appropriately scoped release identity rather than lifting the creation
   restriction. Do not enable deployment credentials before this is in place.
3. In the GitHub repository's Actions secrets, set `CLOUDFLARE_ACCOUNT_ID` to
   the account containing that zone and `CLOUDFLARE_API_TOKEN` to a scoped
   Cloudflare token. The token must be able to create/deploy the `prisk-docs`
   Worker and write Workers Routes for **only this zone**. Do not put either
   value in `wrangler.jsonc`, a commit, or an Actions log. Scope the token to
   the minimum required account and zone; rotate it if exposed.
4. Check that the domain's existing configuration allows these two routes and
   that the site owner is ready for `/prisk` to change hands. The first deploy
   creates the Worker and attaches both routes; no manual hostname-wide route
   is necessary. Do not create a release tag until the credentials and zone
   are ready, since a missing credential will fail the publishing job.

The route for `/prisk` covers the bare URL; `/prisk/*` covers the homepage,
pages, styles and search assets. `assets.base_path: /prisk` maps the built
`site/index.html` to `/prisk/` and `site/getting-started/installation/index.html`
to `/prisk/getting-started/installation/` without copying or nesting the build
output. It requires Wrangler **4.148.0 or later**. The workflow pins that
version and Node 22. Unknown documentation paths return 404, not the homepage.

## Build and publish

`.github/workflows/docs.yml` builds with `mkdocs build --strict` on pull
requests, `v*` tag pushes and manual dispatches. It publishes only after a
successful build on a `v*` tag ref pointing to a commit on `main`; pushes to
`main` do not publish. Release Please creates tags using `GITHUB_TOKEN`, whose
tag pushes do not start other workflows, so
`.github/workflows/release-please.yml` explicitly dispatches Docs on each
newly created release tag. A separately pushed `v*` tag also triggers Docs.

To redeploy manually, run `gh workflow run docs.yml --ref vX.Y.Z`, replacing
`vX.Y.Z` with a release tag created after this change. The publish job rebuilds
from that tag, then deploys `./site` with
`wrangler.jsonc`. A manual run on `main` or a PR branch only builds and tests;
it does not deploy or receive Cloudflare credentials. GitHub Pages is no longer
updated by this workflow; disable its old `gh-pages` source after the cutover
if it is still enabled in repository settings.

To inspect the output locally without publishing:

```sh
.venv/bin/python -m mkdocs build --strict
# Or install docs/requirements.txt into a local Python environment first.
npx --yes wrangler@4.148.0 dev --local --config wrangler.jsonc
```

After the first tagged deployment, verify the live site (including
stylesheets and search) and these URLs:

- `https://wearelunatic.com/prisk` redirects to the canonical `/prisk/`.
- `https://wearelunatic.com/prisk/getting-started/installation/` returns a page.
- `https://wearelunatic.com/prisk/not-a-page/` returns 404.
- `https://wearelunatic.com/` and a non-PRisk path retain their previous site.

If the cutover fails, remove **only** the two PRisk routes in Cloudflare to
restore the prior handling of those paths, or roll back the `prisk-docs`
Worker deployment. Restore the former GitHub Pages publish workflow only if
you intentionally want to publish there again, and keep `site_url` aligned
with the actual public documentation address.

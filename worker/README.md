# deckprep-auth

A small Cloudflare Worker that lets Deckprep sign in to SoundCloud without shipping a
client secret in the app. It keeps nothing: no database, no user data.

It's optional. Registering the SoundCloud app it needs takes an Artist Pro subscription;
without the Worker, Deckprep reads public sets and tracks from SoundCloud's pages.

| Route | What it does |
|---|---|
| `GET /soundcloud/client` | The public client ID for the sign-in link |
| `POST /soundcloud/token` | `{code, code_verifier}` or `{refresh_token}` in, tokens out |
| `GET /soundcloud/resolve?url=…` | A public SoundCloud playlist, album or track, with all tracks |

## Deploy

1. Register an app at <https://soundcloud.com/you/apps> with the redirect URI
   `http://127.0.0.1:43117/callback`.
2. Put its client ID in `wrangler.toml` (`SOUNDCLOUD_CLIENT_ID`).
3. From this folder:

   ```sh
   npx wrangler login
   npx wrangler secret put SOUNDCLOUD_CLIENT_SECRET
   npx wrangler deploy
   ```

4. Put the Worker's address (`https://deckprep-auth.<you>.workers.dev`) in
   `AUTH_WORKER` in `crates/deckprep-core/src/connect.rs`. For testing, the
   `DECKPREP_AUTH_URL` environment variable overrides it.

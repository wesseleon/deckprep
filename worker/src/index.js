// Deckprep's SoundCloud helper. It does three things and keeps nothing:
//   GET  /soundcloud/client            the public client ID, for the sign-in link
//   POST /soundcloud/token             a sign-in code (PKCE) or refresh token in, tokens out
//   GET  /soundcloud/resolve?url=...   a public playlist, album or track, without signing in
// The client secret is a Worker secret (SOUNDCLOUD_CLIENT_SECRET). No database, no logs of
// tokens, no user data. Only soundcloud.com links are fetched, so it is no open proxy.

const REDIRECT = "http://127.0.0.1:43117/callback";
const TOKEN_URL = "https://secure.soundcloud.com/oauth/token";
const API = "https://api.soundcloud.com";
const MAX_TRACKS = 2000;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    try {
      if (!env.SOUNDCLOUD_CLIENT_ID || !env.SOUNDCLOUD_CLIENT_SECRET) return json({ error: "not_configured" }, 503);
      if (url.pathname === "/soundcloud/client" && request.method === "GET") {
        return json({ client_id: env.SOUNDCLOUD_CLIENT_ID, redirect_uri: REDIRECT });
      }
      if (url.pathname === "/soundcloud/token" && request.method === "POST") return await token(request, env);
      if (url.pathname === "/soundcloud/resolve" && request.method === "GET") return await resolve(url, env);
      return json({ error: "not_found" }, 404);
    } catch (e) {
      return json({ error: "upstream", detail: String(e && e.message || e) }, 502);
    }
  },
};

function json(body, status = 200, extra = {}) {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store", ...extra },
  });
}

/** Adds the secret to Deckprep's sign-in code or refresh token and asks SoundCloud for tokens. */
async function token(request, env) {
  let body;
  try {
    body = await request.json();
  } catch {
    return json({ error: "bad_request" }, 400);
  }
  const form = new URLSearchParams({ client_id: env.SOUNDCLOUD_CLIENT_ID, client_secret: env.SOUNDCLOUD_CLIENT_SECRET });
  if (typeof body.code === "string" && typeof body.code_verifier === "string") {
    form.set("grant_type", "authorization_code");
    form.set("code", body.code);
    form.set("code_verifier", body.code_verifier);
    form.set("redirect_uri", REDIRECT);
  } else if (typeof body.refresh_token === "string") {
    form.set("grant_type", "refresh_token");
    form.set("refresh_token", body.refresh_token);
  } else {
    return json({ error: "bad_request" }, 400);
  }
  const res = await fetch(TOKEN_URL, { method: "POST", body: form, headers: { accept: "application/json; charset=utf-8" } });
  const out = await res.json().catch(() => ({}));
  if (!res.ok) return json({ error: out.error || "refused" }, res.status === 400 || res.status === 401 ? 400 : 502);
  // Only what Deckprep needs goes back.
  return json({ access_token: out.access_token, refresh_token: out.refresh_token, expires_in: out.expires_in });
}

/** An app token (client credentials), kept in memory while this Worker instance lives. */
let appToken = null;
async function appAccess(env) {
  if (appToken && appToken.until > Date.now()) return appToken.value;
  const res = await fetch(TOKEN_URL, {
    method: "POST",
    body: new URLSearchParams({ grant_type: "client_credentials" }),
    headers: {
      authorization: "Basic " + btoa(`${env.SOUNDCLOUD_CLIENT_ID}:${env.SOUNDCLOUD_CLIENT_SECRET}`),
      accept: "application/json; charset=utf-8",
    },
  });
  if (!res.ok) throw new Error(`SoundCloud token ${res.status}`);
  const t = await res.json();
  appToken = { value: t.access_token, until: Date.now() + Math.max(60, (t.expires_in || 3600) - 120) * 1000 };
  return appToken.value;
}

function isSoundCloud(link) {
  try {
    const u = new URL(link);
    return u.protocol === "https:" && (u.hostname === "soundcloud.com" || u.hostname.endsWith(".soundcloud.com") || u.hostname === "on.soundcloud.com");
  } catch {
    return false;
  }
}

/** A public link, resolved with the app token; a playlist comes with all its tracks. */
async function resolve(url, env) {
  const link = url.searchParams.get("url") || "";
  if (!isSoundCloud(link)) return json({ error: "not_soundcloud" }, 400);
  const auth = { authorization: `OAuth ${await appAccess(env)}`, accept: "application/json; charset=utf-8" };
  const res = await fetch(`${API}/resolve?url=${encodeURIComponent(link)}`, { headers: auth });
  if (!res.ok) return json({ error: res.status === 404 ? "not_found" : "refused" }, res.status === 404 ? 404 : 502);
  const item = await res.json();
  if (item.kind === "playlist") item.tracks = await allTracks(item, auth);
  return json(item, 200, { "cache-control": "public, max-age=300" });
}

async function allTracks(playlist, auth) {
  const tracks = [];
  let next = `${API}/playlists/${playlist.id}/tracks?limit=200&linked_partitioning=true`;
  while (next && tracks.length < MAX_TRACKS) {
    if (!next.startsWith(API + "/")) break;
    const res = await fetch(next, { headers: auth });
    if (!res.ok) break;
    const page = await res.json();
    tracks.push(...(Array.isArray(page) ? page : page.collection || []));
    next = Array.isArray(page) ? null : page.next_href;
  }
  return tracks.length ? tracks : playlist.tracks || [];
}

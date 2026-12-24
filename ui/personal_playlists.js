/* RMusic Studio — Playlists personnelles locales (0.4.4).
 *
 * Module ES pur :
 * - Aucune dépendance au DOM ni au moteur audio local.
 * - Identité stable via `trackId` (repli `trackRef`) pour éviter les doublons.
 * - Aucun jeton OAuth ni URL brute stockés.
 */

export const PERSONAL_PLAYLISTS_STORAGE_KEY = "rmusic.personal_playlists.v1";
export const MAX_PERSONAL_PLAYLISTS = 50;
export const MAX_PERSONAL_PLAYLIST_TRACKS = 500;
export const MAX_PLAYLIST_NAME_LENGTH = 80;

const ALLOWED_THUMB_PREFIXES = Object.freeze([
  "data:image/jpeg;base64,",
  "data:image/png;base64,",
  "data:image/webp;base64,",
]);

function sanitizeOpaqueId(raw) {
  if (typeof raw !== "string") {
    return null;
  }
  const trimmed = raw.trim();
  if (!trimmed || trimmed.length > 128 || trimmed.includes("://")) {
    return null;
  }
  return trimmed;
}

function sanitizeThumbnail(raw) {
  if (typeof raw !== "string" || raw.length === 0 || raw.length > 240_000) {
    return null;
  }
  return ALLOWED_THUMB_PREFIXES.some((p) => raw.startsWith(p)) ? raw : null;
}

function sanitizeName(raw) {
  if (typeof raw !== "string") {
    return "";
  }
  return raw.trim().slice(0, MAX_PLAYLIST_NAME_LENGTH);
}

function sanitizeTrack(raw) {
  if (!raw || typeof raw !== "object") {
    return null;
  }
  const trackRef = sanitizeOpaqueId(raw.trackRef);
  const trackId = sanitizeOpaqueId(raw.trackId);
  if (!trackRef && !trackId) {
    return null;
  }
  const title = typeof raw.title === "string" ? raw.title.trim().slice(0, 200) : "";
  const channel = typeof raw.channel === "string" ? raw.channel.trim().slice(0, 200) : "";
  const artist =
    typeof raw.artist === "string" && raw.artist.trim()
      ? raw.artist.trim().slice(0, 200)
      : channel;
  const album = typeof raw.album === "string" ? raw.album.trim().slice(0, 200) : "";
  const thumbnail = sanitizeThumbnail(raw.thumbnail);
  const entry = {
    trackRef: trackRef || trackId,
    title: title || "Titre",
    channel: channel || artist,
    artist: artist || channel,
    album,
    availability: raw.availability === "unavailable" ? "unavailable" : "candidate",
  };
  if (trackId) {
    entry.trackId = trackId;
  }
  if (thumbnail) {
    entry.thumbnail = thumbnail;
  }
  return entry;
}

function sameTrack(a, b) {
  if (!a || !b) {
    return false;
  }
  const idA = sanitizeOpaqueId(a.trackId);
  const idB = sanitizeOpaqueId(b.trackId);
  if (idA && idB) {
    return idA === idB;
  }
  const refA = sanitizeOpaqueId(a.trackRef);
  const refB = sanitizeOpaqueId(b.trackRef);
  return Boolean(refA && refB && refA === refB);
}

function safeReadJson(storage, key) {
  if (!storage || typeof storage.getItem !== "function") {
    return null;
  }
  try {
    const raw = storage.getItem(key);
    if (!raw || raw.length > 2_000_000) {
      return null;
    }
    return JSON.parse(raw);
  } catch (_err) {
    return null;
  }
}

function safeWriteJson(storage, key, value) {
  if (!storage || typeof storage.setItem !== "function") {
    return;
  }
  try {
    storage.setItem(key, JSON.stringify(value));
  } catch (_err) {
    // Stockage plein ou désactivé : on conserve l'état en mémoire.
  }
}

function clonePlaylist(pl) {
  return {
    id: pl.id,
    name: pl.name,
    tracks: pl.tracks.map((t) => ({ ...t })),
    createdAt: pl.createdAt,
    updatedAt: pl.updatedAt,
  };
}

/**
 * Crée un magasin de playlists personnelles RMusic persistantes.
 *
 * @param {{ storage?: Pick<Storage, "getItem" | "setItem"> | null, now?: () => number, onChange?: () => void }} [options]
 */
export function createPersonalPlaylistsStore(options = {}) {
  const storage =
    options.storage !== undefined
      ? options.storage
      : typeof globalThis.localStorage !== "undefined"
        ? globalThis.localStorage
        : null;
  const now = typeof options.now === "function" ? options.now : () => Date.now();
  const onChange = typeof options.onChange === "function" ? options.onChange : () => {};

  let seq = 1;
  const loaded = safeReadJson(storage, PERSONAL_PLAYLISTS_STORAGE_KEY);
  /** @type {Array<{ id: string, name: string, tracks: Array<Record<string, unknown>>, createdAt: number, updatedAt: number }>} */
  const playlists = [];

  if (Array.isArray(loaded)) {
    for (const raw of loaded.slice(0, MAX_PERSONAL_PLAYLISTS)) {
      if (!raw || typeof raw !== "object") continue;
      const id = sanitizeOpaqueId(raw.id);
      const name = sanitizeName(raw.name);
      if (!id || !name) continue;
      const m = /^ppl_(\d+)$/.exec(id);
      if (m) {
        seq = Math.max(seq, Number(m[1]) + 1);
      }
      const tracks = [];
      if (Array.isArray(raw.tracks)) {
        for (const rt of raw.tracks.slice(0, MAX_PERSONAL_PLAYLIST_TRACKS)) {
          const clean = sanitizeTrack(rt);
          if (clean && !tracks.some((e) => sameTrack(e, clean))) {
            tracks.push(clean);
          }
        }
      }
      const createdAt = Number.isFinite(raw.createdAt) ? raw.createdAt : now();
      const updatedAt = Number.isFinite(raw.updatedAt) ? raw.updatedAt : createdAt;
      playlists.push({ id, name, tracks, createdAt, updatedAt });
    }
  }

  function persist() {
    safeWriteJson(storage, PERSONAL_PLAYLISTS_STORAGE_KEY, playlists);
  }

  function findIndex(id) {
    return playlists.findIndex((p) => p.id === id);
  }

  function list() {
    return playlists.map(clonePlaylist);
  }

  function get(id) {
    const idx = findIndex(id);
    return idx === -1 ? null : clonePlaylist(playlists[idx]);
  }

  function create(rawName) {
    const name = sanitizeName(rawName);
    if (!name || playlists.length >= MAX_PERSONAL_PLAYLISTS) {
      return null;
    }
    const ts = now();
    const pl = {
      id: "ppl_" + String(seq++),
      name,
      tracks: [],
      createdAt: ts,
      updatedAt: ts,
    };
    playlists.unshift(pl);
    persist();
    onChange();
    return clonePlaylist(pl);
  }

  function rename(id, rawName) {
    const name = sanitizeName(rawName);
    const idx = findIndex(id);
    if (idx === -1 || !name) {
      return false;
    }
    playlists[idx].name = name;
    playlists[idx].updatedAt = now();
    persist();
    onChange();
    return true;
  }

  function remove(id) {
    const idx = findIndex(id);
    if (idx === -1) {
      return false;
    }
    playlists.splice(idx, 1);
    persist();
    onChange();
    return true;
  }

  function addTrack(playlistId, rawTrack) {
    const idx = findIndex(playlistId);
    const track = sanitizeTrack(rawTrack);
    if (idx === -1 || !track) {
      return { ok: false, duplicate: false, playlist: null };
    }
    const pl = playlists[idx];
    if (pl.tracks.some((e) => sameTrack(e, track))) {
      return { ok: false, duplicate: true, playlist: clonePlaylist(pl) };
    }
    if (pl.tracks.length >= MAX_PERSONAL_PLAYLIST_TRACKS) {
      return { ok: false, duplicate: false, playlist: clonePlaylist(pl) };
    }
    pl.tracks.push(track);
    pl.updatedAt = now();
    persist();
    onChange();
    return { ok: true, duplicate: false, playlist: clonePlaylist(pl) };
  }

  function removeTrack(playlistId, trackOrId) {
    const idx = findIndex(playlistId);
    if (idx === -1) {
      return false;
    }
    const pl = playlists[idx];
    let removeIdx = -1;
    if (typeof trackOrId === "string") {
      const key = sanitizeOpaqueId(trackOrId);
      if (!key) return false;
      removeIdx = pl.tracks.findIndex((t) => t.trackId === key || t.trackRef === key);
    } else {
      const target = sanitizeTrack(trackOrId);
      if (!target) return false;
      removeIdx = pl.tracks.findIndex((t) => sameTrack(t, target));
    }
    if (removeIdx === -1) {
      return false;
    }
    pl.tracks.splice(removeIdx, 1);
    pl.updatedAt = now();
    persist();
    onChange();
    return true;
  }

  return Object.freeze({
    list,
    get,
    create,
    rename,
    remove,
    addTrack,
    removeTrack,
  });
}

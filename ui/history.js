/* RMusic Studio — Historique d'écoute, Favoris & Session persistante (0.4.1).
 *
 * Module ES pur :
 * - Aucune dépendance au moteur audio local ni au DOM.
 * - Identité stable via `trackId` (distinct de `trackRef`, temporaire par session).
 * - Stocke uniquement des métadonnées non sensibles (aucun jeton OAuth ni URL brute).
 * - Fonctionne en mémoire si aucun `storage` n'est fourni (ex. tests Node).
 */

export const HISTORY_STORAGE_KEY = "rmusic.history.v1";
export const FAVORITES_STORAGE_KEY = "rmusic.favorites.v1";
export const SESSION_STORAGE_KEY = "rmusic.session.v1";
export const MAX_HISTORY_ITEMS = 100;
export const MAX_FAVORITES_ITEMS = 500;
export const MAX_SESSION_QUEUE = 200;

const ALLOWED_THUMB_PREFIXES = Object.freeze([
  "data:image/jpeg;base64,",
  "data:image/png;base64,",
  "data:image/webp;base64,",
]);

const ALLOWED_REPEAT = new Set(["off", "all", "one"]);

function sanitizeThumbnail(raw) {
  if (typeof raw !== "string" || raw.length === 0 || raw.length > 240_000) {
    return null;
  }
  return ALLOWED_THUMB_PREFIXES.some((p) => raw.startsWith(p)) ? raw : null;
}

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

/**
 * Retourne la clé d'identité stable d'une piste :
 * `trackId` prioritaire, sinon repli sur `trackRef` pour compatibilité.
 */
export function trackIdentityKey(trackOrId) {
  if (typeof trackOrId === "string") {
    return sanitizeOpaqueId(trackOrId);
  }
  if (!trackOrId || typeof trackOrId !== "object") {
    return null;
  }
  return sanitizeOpaqueId(trackOrId.trackId) || sanitizeOpaqueId(trackOrId.trackRef);
}

function sameTrackIdentity(a, b) {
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
    if (!raw || raw.length > 1_500_000) {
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
    // Stockage plein ou désactivé : on garde l'état en mémoire.
  }
}

function safeRemove(storage, key) {
  if (!storage || typeof storage.removeItem !== "function") {
    return;
  }
  try {
    storage.removeItem(key);
  } catch (_err) {
    // Ignore storage removal errors.
  }
}

function deduplicateTracks(items) {
  const result = [];
  for (const item of items) {
    if (!result.some((existing) => sameTrackIdentity(existing, item))) {
      result.push(item);
    }
  }
  return result;
}

function sanitizeSession(raw) {
  if (!raw || typeof raw !== "object") {
    return null;
  }
  const currentTrack = raw.currentTrack ? sanitizeTrack(raw.currentTrack) : null;
  const queueEntries = Array.isArray(raw.queueEntries)
    ? raw.queueEntries.map(sanitizeTrack).filter(Boolean).slice(0, MAX_SESSION_QUEUE)
    : [];
  const queueIndex =
    Number.isInteger(raw.queueIndex) && raw.queueIndex >= 0 && raw.queueIndex < queueEntries.length
      ? raw.queueIndex
      : null;
  const positionMs =
    Number.isFinite(raw.positionMs) && raw.positionMs >= 0 ? Math.floor(raw.positionMs) : 0;
  const volume =
    Number.isFinite(raw.volume) && raw.volume >= 0 && raw.volume <= 1 ? raw.volume : 1;
  const repeat = ALLOWED_REPEAT.has(raw.repeat) ? raw.repeat : "off";
  const shuffle = Boolean(raw.shuffle);
  const lastPlaylistRef = sanitizeOpaqueId(raw.lastPlaylistRef);
  const savedAt = Number.isFinite(raw.savedAt) ? raw.savedAt : 0;
  return {
    currentTrack,
    positionMs,
    queueEntries,
    queueIndex,
    shuffle,
    repeat,
    volume,
    lastPlaylistRef,
    savedAt,
  };
}

/**
 * Crée un magasin indépendant d'historique, de favoris et de session RMusic.
 *
 * @param {{ storage?: Pick<Storage, "getItem" | "setItem"> & { removeItem?: (key: string) => void } | null, now?: () => number, onChange?: () => void }} [options]
 */
export function createLibraryStore(options = {}) {
  const storage =
    options.storage !== undefined
      ? options.storage
      : typeof globalThis.localStorage !== "undefined"
        ? globalThis.localStorage
        : null;
  const now = typeof options.now === "function" ? options.now : () => Date.now();
  const onChange = typeof options.onChange === "function" ? options.onChange : () => {};

  const loadedHistory = safeReadJson(storage, HISTORY_STORAGE_KEY);
  const history = Array.isArray(loadedHistory)
    ? loadedHistory
        .map((item) => {
          const clean = sanitizeTrack(item);
          if (!clean) return null;
          const playedAt = Number.isFinite(item.playedAt) ? item.playedAt : now();
          return { ...clean, playedAt };
        })
        .filter(Boolean)
        .slice(0, MAX_HISTORY_ITEMS)
    : [];

  const loadedFavs = safeReadJson(storage, FAVORITES_STORAGE_KEY);
  const favorites = Array.isArray(loadedFavs)
    ? deduplicateTracks(
        loadedFavs
          .map((item) => {
            const clean = sanitizeTrack(item);
            if (!clean) return null;
            const addedAt = Number.isFinite(item.addedAt) ? item.addedAt : now();
            return { ...clean, addedAt };
          })
          .filter(Boolean)
      ).slice(0, MAX_FAVORITES_ITEMS)
    : [];

  function persistHistory() {
    safeWriteJson(storage, HISTORY_STORAGE_KEY, history);
  }

  function persistFavorites() {
    safeWriteJson(storage, FAVORITES_STORAGE_KEY, favorites);
  }

  function recordPlay(track) {
    const clean = sanitizeTrack(track);
    if (!clean) {
      return null;
    }
    if (history.length > 0 && sameTrackIdentity(history[0], clean)) {
      history[0] = { ...clean, playedAt: now() };
    } else {
      history.unshift({ ...clean, playedAt: now() });
      if (history.length > MAX_HISTORY_ITEMS) {
        history.length = MAX_HISTORY_ITEMS;
      }
    }
    persistHistory();
    onChange();
    return { ...history[0] };
  }

  function getRecent(limit = MAX_HISTORY_ITEMS) {
    const n = Number.isFinite(limit) ? Math.max(0, Math.floor(limit)) : MAX_HISTORY_ITEMS;
    return history.slice(0, n).map((item) => ({ ...item }));
  }

  function getLastTrack() {
    return history.length > 0 ? { ...history[0] } : null;
  }

  function isFavorite(trackOrRef) {
    if (typeof trackOrRef === "string") {
      const key = sanitizeOpaqueId(trackOrRef);
      if (!key) return false;
      return favorites.some(
        (item) => item.trackId === key || item.trackRef === key
      );
    }
    const clean = sanitizeTrack(trackOrRef);
    if (!clean) {
      return false;
    }
    return favorites.some((item) => sameTrackIdentity(item, clean));
  }

  function toggleFavorite(track) {
    const clean = sanitizeTrack(track);
    if (!clean) {
      return false;
    }
    const idx = favorites.findIndex((item) => sameTrackIdentity(item, clean));
    let added = false;
    if (idx !== -1) {
      favorites.splice(idx, 1);
      added = false;
    } else {
      favorites.unshift({ ...clean, addedAt: now() });
      if (favorites.length > MAX_FAVORITES_ITEMS) {
        favorites.length = MAX_FAVORITES_ITEMS;
      }
      added = true;
    }
    persistFavorites();
    onChange();
    return added;
  }

  function getFavorites() {
    return favorites.map((item) => ({ ...item }));
  }

  function clearHistory() {
    history.length = 0;
    persistHistory();
    onChange();
  }

  function saveSession(sessionState) {
    const clean = sanitizeSession({ ...sessionState, savedAt: now() });
    if (!clean) {
      return null;
    }
    safeWriteJson(storage, SESSION_STORAGE_KEY, clean);
    return clean;
  }

  function loadSession() {
    return sanitizeSession(safeReadJson(storage, SESSION_STORAGE_KEY));
  }

  function clearSession() {
    safeRemove(storage, SESSION_STORAGE_KEY);
  }

  return Object.freeze({
    recordPlay,
    getRecent,
    getLastTrack,
    isFavorite,
    toggleFavorite,
    getFavorites,
    clearHistory,
    saveSession,
    loadSession,
    clearSession,
  });
}

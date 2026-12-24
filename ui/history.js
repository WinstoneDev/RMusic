/* RMusic Studio — Historique d'écoute & Favoris indépendants du moteur local (0.3.2).
 *
 * Module ES pur :
 * - Aucune dépendance au moteur audio local ni au DOM.
 * - Stocke uniquement des métadonnées non sensibles (`trackRef`, titre, artiste,
 *   album, miniature data: URI optionnelle, horodatage). Jamais de jeton ni d'URL brute.
 * - Fonctionne en mémoire si aucun `storage` n'est fourni (ex. tests Node).
 */

export const HISTORY_STORAGE_KEY = "rmusic.history.v1";
export const FAVORITES_STORAGE_KEY = "rmusic.favorites.v1";
export const MAX_HISTORY_ITEMS = 100;
export const MAX_FAVORITES_ITEMS = 500;

const ALLOWED_THUMB_PREFIXES = Object.freeze([
  "data:image/jpeg;base64,",
  "data:image/png;base64,",
  "data:image/webp;base64,",
]);

function sanitizeThumbnail(raw) {
  if (typeof raw !== "string" || raw.length === 0 || raw.length > 240_000) {
    return null;
  }
  return ALLOWED_THUMB_PREFIXES.some((p) => raw.startsWith(p)) ? raw : null;
}

function sanitizeTrack(raw) {
  if (!raw || typeof raw !== "object" || typeof raw.trackRef !== "string") {
    return null;
  }
  const trackRef = raw.trackRef.trim();
  if (!trackRef || trackRef.length > 128 || trackRef.includes("://")) {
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
    trackRef,
    title: title || "Titre",
    channel: channel || artist,
    artist: artist || channel,
    album,
    availability: raw.availability === "unavailable" ? "unavailable" : "candidate",
  };
  if (thumbnail) {
    entry.thumbnail = thumbnail;
  }
  return entry;
}

function safeReadJson(storage, key) {
  if (!storage || typeof storage.getItem !== "function") {
    return null;
  }
  try {
    const raw = storage.getItem(key);
    if (!raw || raw.length > 1_000_000) {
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

/**
 * Crée un magasin indépendant d'historique et de favoris RMusic.
 *
 * @param {{ storage?: Pick<Storage, "getItem" | "setItem"> | null, now?: () => number, onChange?: () => void }} [options]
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
    ? loadedFavs
        .map((item) => {
          const clean = sanitizeTrack(item);
          if (!clean) return null;
          const addedAt = Number.isFinite(item.addedAt) ? item.addedAt : now();
          return { ...clean, addedAt };
        })
        .filter(Boolean)
        .slice(0, MAX_FAVORITES_ITEMS)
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
    if (history.length > 0 && history[0].trackRef === clean.trackRef) {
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

  function isFavorite(trackRef) {
    if (typeof trackRef !== "string" || !trackRef) {
      return false;
    }
    return favorites.some((item) => item.trackRef === trackRef);
  }

  function toggleFavorite(track) {
    const clean = sanitizeTrack(track);
    if (!clean) {
      return false;
    }
    const idx = favorites.findIndex((item) => item.trackRef === clean.trackRef);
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

  return Object.freeze({
    recordPlay,
    getRecent,
    getLastTrack,
    isFavorite,
    toggleFavorite,
    getFavorites,
    clearHistory,
  });
}

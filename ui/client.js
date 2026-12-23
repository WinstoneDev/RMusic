/* RMusic Studio — Client IPC fermé pour les sept commandes locales (T11). */

export const MAX_QUERY_CHARS = 200;
export const MAX_REF_CHARS = 128;

export const ALLOWED_ERROR_CODES = Object.freeze([
  "invalid",
  "canceled",
  "signed_out",
  "offline",
  "quota",
  "unavailable",
  "player",
  "internal",
]);

const ERROR_MESSAGES = Object.freeze({
  invalid: "Requête ou référence invalide.",
  canceled: "Opération annulée.",
  signed_out: "Session déconnectée ou expirée. Reconnectez-vous pour continuer.",
  offline: "Service hors ligne ou transport réseau non configuré.",
  quota: "Quota API temporairement atteint. Réessayez plus tard.",
  unavailable: "Ce titre ou cette liste n’est plus disponible.",
  player: "Le lecteur officiel n’a pas pu être ouvert.",
  internal: "Erreur interne temporaire.",
});

export function normalizeErrorCode(err) {
  const candidate =
    typeof err === "string"
      ? err
      : err && typeof err.code === "string"
        ? err.code
        : err && typeof err.message === "string"
          ? err.message
          : "";
  return ALLOWED_ERROR_CODES.includes(candidate) ? candidate : "internal";
}

export function errorMessageFor(code) {
  const normalized = normalizeErrorCode(code);
  return ERROR_MESSAGES[normalized];
}

export function isValidRef(value) {
  if (typeof value !== "string" || value.length === 0 || value.length > MAX_REF_CHARS) {
    return false;
  }
  if (value.includes("://")) {
    return false;
  }
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x21 || code > 0x7e) {
      return false;
    }
  }
  return true;
}

function defaultInvoke(command, payload) {
  const internals = globalThis.__TAURI_INTERNALS__;
  if (internals && typeof internals.invoke === "function") {
    return internals.invoke(command, payload);
  }
  return Promise.reject("offline");
}

function makeClientError(code) {
  const normalized = normalizeErrorCode(code);
  const error = new Error(ERROR_MESSAGES[normalized]);
  error.code = normalized;
  return error;
}

function assertOptionalCursor(cursor) {
  if (cursor === undefined || cursor === null) {
    return null;
  }
  if (!isValidRef(cursor)) {
    throw makeClientError("invalid");
  }
  return cursor;
}

function sanitizeTrack(raw) {
  if (!raw || typeof raw !== "object") {
    return null;
  }
  if (!isValidRef(raw.trackRef)) {
    return null;
  }
  const title = typeof raw.title === "string" ? raw.title.slice(0, 512) : "";
  const channel = typeof raw.channel === "string" ? raw.channel.slice(0, 512) : "";
  const availability = raw.availability === "unavailable" ? "unavailable" : "candidate";
  return Object.freeze({
    trackRef: raw.trackRef,
    title,
    channel,
    availability,
  });
}

function sanitizePlaylist(raw) {
  if (!raw || typeof raw !== "object") {
    return null;
  }
  if (!isValidRef(raw.playlistRef)) {
    return null;
  }
  const title = typeof raw.title === "string" ? raw.title.slice(0, 512) : "";
  return Object.freeze({
    playlistRef: raw.playlistRef,
    title,
  });
}

function sanitizePage(raw, mapItem) {
  if (!raw || typeof raw !== "object" || !Array.isArray(raw.items)) {
    throw makeClientError("internal");
  }
  const items = [];
  for (const entry of raw.items.slice(0, 50)) {
    const clean = mapItem(entry);
    if (clean) {
      items.push(clean);
    }
  }
  const next = raw.next === null || raw.next === undefined ? null : raw.next;
  if (next !== null && !isValidRef(next)) {
    throw makeClientError("internal");
  }
  return Object.freeze({
    items: Object.freeze(items),
    next,
  });
}

function sanitizeStatus(raw, expected) {
  if (!raw || typeof raw !== "object" || raw.status !== expected) {
    throw makeClientError("internal");
  }
  return Object.freeze({ status: expected });
}

export function createStudioClient(options = {}) {
  const invoke = typeof options.invoke === "function" ? options.invoke : defaultInvoke;

  async function call(command, payload) {
    try {
      return await invoke(command, payload);
    } catch (err) {
      throw makeClientError(err);
    }
  }

  return Object.freeze({
    async connect() {
      const response = await call("connect", {});
      return sanitizeStatus(response, "connected");
    },

    async disconnect() {
      const response = await call("disconnect", {});
      return sanitizeStatus(response, "disconnected");
    },

    async search(query, cursor = null) {
      if (typeof query !== "string") {
        throw makeClientError("invalid");
      }
      const trimmed = query.trim();
      if (trimmed.length === 0 || [...trimmed].length > MAX_QUERY_CHARS) {
        throw makeClientError("invalid");
      }
      const validCursor = assertOptionalCursor(cursor);
      const payload = validCursor === null ? { query: trimmed } : { query: trimmed, cursor: validCursor };
      const response = await call("search", payload);
      return sanitizePage(response, sanitizeTrack);
    },

    async playlists(cursor = null) {
      const validCursor = assertOptionalCursor(cursor);
      const payload = validCursor === null ? {} : { cursor: validCursor };
      const response = await call("playlists", payload);
      return sanitizePage(response, sanitizePlaylist);
    },

    async tracks(playlistRef, cursor = null) {
      if (!isValidRef(playlistRef)) {
        throw makeClientError("invalid");
      }
      const validCursor = assertOptionalCursor(cursor);
      const payload =
        validCursor === null ? { playlistRef } : { playlistRef, cursor: validCursor };
      const response = await call("tracks", payload);
      return sanitizePage(response, sanitizeTrack);
    },

    async select(trackRef) {
      if (!isValidRef(trackRef)) {
        throw makeClientError("invalid");
      }
      const response = await call("select", { trackRef });
      return sanitizeStatus(response, "opened");
    },

    async closePlayer() {
      const response = await call("close_player", {});
      return sanitizeStatus(response, "closed");
    },
  });
}

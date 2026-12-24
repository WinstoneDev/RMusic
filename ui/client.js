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

const ALLOWED_THUMB_PREFIXES = Object.freeze([
  "data:image/jpeg;base64,",
  "data:image/png;base64,",
  "data:image/webp;base64,",
]);

function sanitizeThumbnail(raw) {
  if (typeof raw !== "string" || raw.length === 0 || raw.length > 240_000) {
    return null;
  }
  return ALLOWED_THUMB_PREFIXES.some((prefix) => raw.startsWith(prefix)) ? raw : null;
}

function sanitizeBounds(bounds) {
  if (!bounds || typeof bounds !== "object") {
    return null;
  }
  const { x, y, width, height } = bounds;
  if (
    !Number.isFinite(x) ||
    !Number.isFinite(y) ||
    !Number.isFinite(width) ||
    !Number.isFinite(height) ||
    x < 0 ||
    y < 0 ||
    x > 8192 ||
    y > 8192 ||
    width < 200 ||
    height < 150 ||
    width > 8192 ||
    height > 8192
  ) {
    return null;
  }
  return { x, y, width, height };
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
  const thumbnail = sanitizeThumbnail(raw.thumbnail);
  return Object.freeze(
    thumbnail
      ? { trackRef: raw.trackRef, title, channel, availability, thumbnail }
      : { trackRef: raw.trackRef, title, channel, availability }
  );
}

function sanitizePlaylist(raw) {
  if (!raw || typeof raw !== "object") {
    return null;
  }
  if (!isValidRef(raw.playlistRef)) {
    return null;
  }
  const title = typeof raw.title === "string" ? raw.title.slice(0, 512) : "";
  const thumbnail = sanitizeThumbnail(raw.thumbnail);
  return Object.freeze(
    thumbnail
      ? { playlistRef: raw.playlistRef, title, thumbnail }
      : { playlistRef: raw.playlistRef, title }
  );
}

function sanitizeChannel(raw) {
  if (!raw || typeof raw !== "object" || !isValidRef(raw.channelRef)) {
    return null;
  }
  const title = typeof raw.title === "string" ? raw.title.slice(0, 512) : "";
  const thumbnail = sanitizeThumbnail(raw.thumbnail);
  return Object.freeze(
    thumbnail
      ? { channelRef: raw.channelRef, title, thumbnail }
      : { channelRef: raw.channelRef, title }
  );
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

    async restoreSession() {
      const response = await call("restore_session", {});
      if (!response || typeof response !== "object") {
        return { status: "disconnected" };
      }
      return { status: response.status === "connected" ? "connected" : "disconnected" };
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

    async select(trackRef, bounds = null) {
      if (!isValidRef(trackRef)) {
        throw makeClientError("invalid");
      }
      const cleanBounds = sanitizeBounds(bounds);
      const payload = cleanBounds ? { trackRef, bounds: cleanBounds } : { trackRef };
      const response = await call("select", payload);
      return sanitizeStatus(response, "opened");
    },

    async resizePlayer(bounds) {
      const cleanBounds = sanitizeBounds(bounds);
      if (!cleanBounds) {
        return null;
      }
      const response = await call("resize_player", cleanBounds);
      return sanitizeStatus(response, "resized");
    },

    async closePlayer() {
      const response = await call("close_player", {});
      return sanitizeStatus(response, "closed");
    },

    async openOfficialLink(trackRef) {
      if (!isValidRef(trackRef)) {
        throw makeClientError("invalid");
      }
      const response = await call("open_official_link", { trackRef });
      return sanitizeStatus(response, "opened");
    },

    async ytmOpenLogin() {
      const response = await call("ytm_open_login", {});
      return sanitizeStatus(response, "opened");
    },

    async ytmHideWindow() {
      const response = await call("ytm_hide_window", {});
      return sanitizeStatus(response, "hidden");
    },

    async likedVideos(cursor = null) {
      const cleanCursor = assertOptionalCursor(cursor);
      const response = await call("liked_videos", cleanCursor ? { cursor: cleanCursor } : {});
      return sanitizePage(response, sanitizeTrack);
    },

    async subscriptions(cursor = null) {
      const cleanCursor = assertOptionalCursor(cursor);
      const response = await call("subscriptions", cleanCursor ? { cursor: cleanCursor } : {});
      return sanitizePage(response, sanitizeChannel);
    },

    async musicTrends(regionCode = "FR") {
      const clean = typeof regionCode === "string" ? regionCode.trim().toUpperCase() : "FR";
      if (!/^[A-Z]{2}$/.test(clean)) {
        throw makeClientError("invalid");
      }
      const response = await call("music_trends", { regionCode: clean });
      return sanitizePage(response, sanitizeTrack);
    },

    async trackRating(trackRef) {
      if (!isValidRef(trackRef)) {
        throw makeClientError("invalid");
      }
      const raw = await call("track_rating", { trackRef });
      if (!raw || typeof raw !== "object" || raw.trackRef !== trackRef) {
        return Object.freeze({ trackRef, rating: "unknown", canWrite: false });
      }
      const allowed = ["like", "dislike", "none", "unknown"];
      const rating = allowed.includes(raw.rating) ? raw.rating : "unknown";
      return Object.freeze({
        trackRef,
        rating,
        canWrite: Boolean(raw.canWrite),
      });
    },

    async setTrackRating(trackRef, rating) {
      if (!isValidRef(trackRef) || (rating !== "like" && rating !== "none")) {
        throw makeClientError("invalid");
      }
      const raw = await call("set_track_rating", { trackRef, rating });
      if (!raw || typeof raw !== "object" || raw.trackRef !== trackRef) {
        throw makeClientError("invalid");
      }
      const allowed = ["like", "none", "unknown"];
      return Object.freeze({
        trackRef,
        rating: allowed.includes(raw.rating) ? raw.rating : "unknown",
        canWrite: Boolean(raw.canWrite),
      });
    },

    async artistMetadata(name) {
      if (typeof name !== "string") {
        throw makeClientError("invalid");
      }
      const trimmed = name.trim();
      if (trimmed.length < 2 || [...trimmed].length > 160) {
        return null;
      }
      const raw = await call("metadata_artist", { name: trimmed });
      if (!raw || typeof raw !== "object" || typeof raw.name !== "string") {
        return null;
      }
      const thumbDataUri = sanitizeThumbnail(raw.thumbDataUri);
      return Object.freeze({
        name: raw.name.trim().slice(0, 160),
        genre: typeof raw.genre === "string" ? raw.genre.trim().slice(0, 160) : "",
        style: typeof raw.style === "string" ? raw.style.trim().slice(0, 160) : "",
        country: typeof raw.country === "string" ? raw.country.trim().slice(0, 160) : "",
        formedYear: Number.isInteger(raw.formedYear) ? raw.formedYear : null,
        biography: typeof raw.biography === "string" ? raw.biography.trim().slice(0, 1200) : "",
        ...(thumbDataUri ? { thumbDataUri } : {}),
      });
    },

    async ytmStatus() {
      return await call("ytm_status", {});
    },

    async ytmGetSettings() {
      return await call("ytm_get_settings", {});
    },

    async ytmSetAudioQuality(audioQuality) {
      return await call("ytm_set_audio_quality", { audioQuality });
    },

    async providerCapabilities() {
      return await call("provider_capabilities", {});
    },

    async localImportFiles() {
      const response = await call("local_import_files", {});
      return sanitizeImportResponse(response);
    },

    async localImportFolder() {
      const response = await call("local_import_folder", {});
      return sanitizeImportResponse(response);
    },

    async localLibrary(query = null) {
      const payload = typeof query === "string" && query.trim().length > 0 ? { query: query.trim() } : {};
      const response = await call("local_library", payload);
      return Array.isArray(response) ? response.map(sanitizeUnifiedTrack).filter(Boolean) : [];
    },

    async localRemoveTrack(trackRef) {
      if (!isValidRef(trackRef)) {
        throw makeClientError("invalid");
      }
      return await call("local_remove_track", { trackRef });
    },

    async localHistory() {
      const response = await call("local_history", {});
      return Array.isArray(response) ? response.slice(0, 200) : [];
    },

    async localLyrics(trackRef) {
      if (!isValidRef(trackRef)) {
        throw makeClientError("invalid");
      }
      return await call("local_lyrics", { trackRef });
    },

    async playerState() {
      return await call("player_state", {});
    },

    async playerControl(action, value = null) {
      const payload = value === null || value === undefined ? { action } : { action, value };
      return await call("player_control", payload);
    },

    async playerLoadLocal(trackRef, queueRefs = null, startMs = 0, autoplay = true) {
      if (!isValidRef(trackRef)) {
        throw makeClientError("invalid");
      }
      const payload = { trackRef, startMs, autoplay };
      if (Array.isArray(queueRefs)) {
        payload.queueRefs = queueRefs.filter(isValidRef);
      }
      return await call("player_load_local", payload);
    },

    async playerSetQueue(queueRefs, activeIndex = null) {
      const payload = {
        queueRefs: Array.isArray(queueRefs) ? queueRefs.filter(isValidRef) : [],
        activeIndex: typeof activeIndex === "number" ? activeIndex : null,
      };
      return await call("player_set_queue", payload);
    },

    async playerResumeState() {
      return await call("player_resume_state", {});
    },
  });
}

function sanitizeUnifiedTrack(raw) {
  if (!raw || typeof raw !== "object" || !isValidRef(raw.trackRef)) {
    return null;
  }
  const title = typeof raw.title === "string" ? raw.title.slice(0, 512) : "";
  const artist = typeof raw.artist === "string" ? raw.artist.slice(0, 512) : "";
  const album = typeof raw.album === "string" ? raw.album.slice(0, 512) : "";
  const durationMs = Number.isFinite(raw.durationMs) && raw.durationMs >= 0 ? raw.durationMs : 0;
  const thumbnail = sanitizeThumbnail(raw.thumbnail);
  const availability = raw.availability === "unavailable" ? "unavailable" : "candidate";
  const format = typeof raw.format === "string" ? raw.format.slice(0, 16) : null;
  return Object.freeze({
    trackRef: raw.trackRef,
    provider: raw.provider === "youtube_music" ? "youtube_music" : "local",
    title,
    channel: artist,
    artist,
    album,
    durationMs,
    duration: formatDuration(durationMs),
    availability,
    hasLyrics: Boolean(raw.hasLyrics),
    format,
    ...(thumbnail ? { thumbnail } : {}),
  });
}

function sanitizeImportResponse(raw) {
  const summary =
    raw && raw.summary && typeof raw.summary === "object"
      ? {
          added: Number(raw.summary.added) || 0,
          updated: Number(raw.summary.updated) || 0,
          skipped: Number(raw.summary.skipped) || 0,
          total: Number(raw.summary.total) || 0,
        }
      : { added: 0, updated: 0, skipped: 0, total: 0 };
  const tracks =
    raw && Array.isArray(raw.tracks) ? raw.tracks.map(sanitizeUnifiedTrack).filter(Boolean) : [];
  return { summary, tracks };
}

export function formatDuration(ms) {
  if (!Number.isFinite(ms) || ms <= 0) {
    return "--:--";
  }
  const totalSec = Math.floor(ms / 1000);
  const minutes = Math.floor(totalSec / 60);
  const seconds = totalSec % 60;
  return `${minutes}:${String(seconds).padStart(2, "0")}`;
}

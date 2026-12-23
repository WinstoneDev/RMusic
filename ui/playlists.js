/* RMusic Studio — Contrôleur des playlists paginées et passage manuel (T12). */
import { errorMessageFor, isValidRef, normalizeErrorCode } from "./client.js";
import { findNextEntry } from "./queue.js";

/**
 * Gère les playlists en lecture seule, leurs pistes paginées,
 * la préparation de la file de séance (sans altérer la source)
 * et le passage manuel au titre suivant.
 */
export function createPlaylistsController(client, queue, onChange = () => {}) {
  let sessionEpoch = 0;
  let listsEpoch = 0;
  let tracksEpoch = 0;

  const state = {
    playlists: [],
    playlistsNext: null,
    activePlaylistRef: null,
    activePlaylistTitle: "",
    tracks: [],
    tracksNext: null,
    currentEntryId: null,
    loadingLists: false,
    loadingTracks: false,
    errorCode: null,
    errorMessage: null,
  };

  function getSnapshot() {
    return {
      playlists: state.playlists.slice(),
      playlistsNext: state.playlistsNext,
      activePlaylistRef: state.activePlaylistRef,
      activePlaylistTitle: state.activePlaylistTitle,
      tracks: state.tracks.slice(),
      tracksNext: state.tracksNext,
      currentEntryId: state.currentEntryId,
      loadingLists: state.loadingLists,
      loadingTracks: state.loadingTracks,
      errorCode: state.errorCode,
      errorMessage: state.errorMessage,
    };
  }

  function emit() {
    onChange(getSnapshot());
  }

  function resetState() {
    sessionEpoch += 1;
    listsEpoch += 1;
    tracksEpoch += 1;
    state.playlists = [];
    state.playlistsNext = null;
    state.activePlaylistRef = null;
    state.activePlaylistTitle = "";
    state.tracks = [];
    state.tracksNext = null;
    state.currentEntryId = null;
    state.loadingLists = false;
    state.loadingTracks = false;
    state.errorCode = null;
    state.errorMessage = null;
    queue.clear();
  }

  function purge() {
    resetState();
    emit();
  }

  function applyError(err) {
    const code = normalizeErrorCode(err);
    state.errorCode = code;
    state.errorMessage = errorMessageFor(code);
    state.loadingLists = false;
    state.loadingTracks = false;
    if (code === "signed_out") {
      resetState();
      state.errorCode = "signed_out";
      state.errorMessage = errorMessageFor("signed_out");
    }
    return code;
  }

  async function loadPlaylists(cursor = null) {
    if (cursor !== null && !isValidRef(cursor)) {
      const code = applyError("invalid");
      emit();
      return { ok: false, code };
    }
    const opSession = sessionEpoch;
    const opLists = ++listsEpoch;
    state.loadingLists = true;
    state.errorCode = null;
    state.errorMessage = null;
    emit();

    try {
      const page = await client.playlists(cursor);
      if (opSession !== sessionEpoch || opLists !== listsEpoch) {
        return { dropped: true };
      }
      state.loadingLists = false;
      state.playlists =
        cursor === null ? page.items.slice() : state.playlists.concat(page.items);
      state.playlistsNext = page.next;
      emit();
      return { ok: true, items: state.playlists.slice(), next: state.playlistsNext };
    } catch (err) {
      if (opSession !== sessionEpoch || opLists !== listsEpoch) {
        return { dropped: true };
      }
      const code = applyError(err);
      emit();
      return { ok: false, code };
    }
  }

  async function openPlaylist(playlistRef, cursor = null) {
    if (!isValidRef(playlistRef) || (cursor !== null && !isValidRef(cursor))) {
      const code = applyError("invalid");
      emit();
      return { ok: false, code };
    }
    const opSession = sessionEpoch;
    const opTracks = ++tracksEpoch;
    const isNextPage = cursor !== null && state.activePlaylistRef === playlistRef;
    const found = state.playlists.find((pl) => pl.playlistRef === playlistRef);

    state.activePlaylistRef = playlistRef;
    state.activePlaylistTitle = found
      ? found.title
      : isNextPage
        ? state.activePlaylistTitle
        : "";
    state.loadingTracks = true;
    state.errorCode = null;
    state.errorMessage = null;
    if (!isNextPage) {
      state.tracks = [];
      state.tracksNext = null;
    }
    emit();

    try {
      const page = await client.tracks(playlistRef, cursor);
      if (opSession !== sessionEpoch || opTracks !== tracksEpoch) {
        return { dropped: true };
      }
      state.loadingTracks = false;
      state.tracks = isNextPage ? state.tracks.concat(page.items) : page.items.slice();
      state.tracksNext = page.next;
      emit();
      return { ok: true, items: state.tracks.slice(), next: state.tracksNext };
    } catch (err) {
      if (opSession !== sessionEpoch || opTracks !== tracksEpoch) {
        return { dropped: true };
      }
      const code = applyError(err);
      emit();
      return { ok: false, code };
    }
  }

  /**
   * Prépare la file de séance temporaire à partir des pistes chargées.
   * Conserve l'ordre, les doublons et signale les pistes indisponibles
   * sans modifier la playlist source.
   */
  function prepareQueueFromPlaylist({ replace = false } = {}) {
    if (replace) {
      queue.clear();
      state.currentEntryId = null;
    }
    let added = 0;
    let unavailableCount = 0;
    for (const track of state.tracks) {
      queue.add(
        track.thumbnail
          ? {
              trackRef: track.trackRef,
              title: track.title,
              channel: track.channel,
              availability: track.availability === "unavailable" ? "unavailable" : "candidate",
              thumbnail: track.thumbnail,
            }
          : {
              trackRef: track.trackRef,
              title: track.title,
              channel: track.channel,
              availability: track.availability === "unavailable" ? "unavailable" : "candidate",
            }
      );
      added += 1;
      if (track.availability === "unavailable") {
        unavailableCount += 1;
      }
    }
    emit();
    return { ok: true, added, unavailableCount };
  }

  /**
   * Retourne la prochaine entrée lisible dans la file de séance (sans sélection automatique).
   * Les pistes marquées `unavailable` restent dans la file mais sont sautées lors du passage.
   */
  function peekNextCandidate() {
    const entries = queue.snapshot().entries;
    return findNextEntry(
      entries,
      state.currentEntryId,
      (entry) => entry && entry.track && entry.track.availability !== "unavailable"
    );
  }

  function markEntryCurrent(entryId) {
    state.currentEntryId = entryId;
    emit();
  }

  function advanceManually() {
    const nextEntry = peekNextCandidate();
    if (!nextEntry) {
      return { ok: false, code: "unavailable", entry: null };
    }
    state.currentEntryId = nextEntry.entryId;
    emit();
    return { ok: true, entry: nextEntry };
  }

  return Object.freeze({
    getSnapshot,
    loadPlaylists,
    openPlaylist,
    prepareQueueFromPlaylist,
    peekNextCandidate,
    markEntryCurrent,
    advanceManually,
    purge,
  });
}

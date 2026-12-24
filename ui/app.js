import { createWelcome, finishShelves } from "./home.js";
import {
  clearChildren,
  createErrorCard,
  createStateCard,
  createThumb,
  el,
  formatIndex,
  formatRelativeDate,
  isSafeDataImage,
} from "./dom.js";
import { createNavHistory } from "./history-nav.js";
import { renderSettingsView } from "./settings.js";
import { renderArtistView } from "./artist.js";
import { renderAlbumView } from "./album.js";
import { renderLibraryView } from "./library.js";
import { parseArtistCredits, stripTrailingTopic } from "./artist_credits.js";
import { parseLyricsDocument } from "./lyrics_parser.js";
import { createEmptyPreferences } from "./recommendations.js";
/* RMusic Studio — Contrôleur de recherche et interface locale (T11, D25). */
import {
  createStudioClient,
  errorMessageFor,
  MAX_QUERY_CHARS,
  normalizeErrorCode,
} from "./client.js";
import { createPlaylistsController } from "./playlists.js";
import { createPlaybackController } from "./playback.js";
import { createLibraryStore } from "./history.js";
import { createPersonalPlaylistsStore } from "./personal_playlists.js";
import { createSessionQueue } from "./queue.js";

const COMPACT_BREAKPOINT = 1099;

/**
 * Crée un contrôleur asynchrone sans dépendance au DOM.
 * Ignore toute réponse tardive après une nouvelle recherche, une sélection
 * concurrente ou une fermeture du lecteur.
 */
export function createStudioController(client, onChange = () => {}) {
  let searchEpoch = 0;
  let selectEpoch = 0;

  const state = {
    busy: false,
    lastQuery: "",
    searchResults: [],
    searchNext: null,
    selectedTrack: null,
    errorCode: null,
    errorMessage: null,
    notice: "",
  };

  function emit() {
    onChange(getSnapshot());
  }

  function getSnapshot() {
    return {
      busy: state.busy,
      lastQuery: state.lastQuery,
      searchResults: state.searchResults.slice(),
      searchNext: state.searchNext,
      selectedTrack: state.selectedTrack ? { ...state.selectedTrack } : null,
      errorCode: state.errorCode,
      errorMessage: state.errorMessage,
      notice: state.notice,
    };
  }

  function applyError(code) {
    const normalized = normalizeErrorCode(code);
    state.errorCode = normalized;
    state.errorMessage = errorMessageFor(normalized);
    state.busy = false;
    state.notice = state.errorMessage;
    return normalized;
  }

  async function search(rawQuery, cursor = null) {
    const query = typeof rawQuery === "string" ? rawQuery.trim() : "";
    if (query.length === 0 || [...query].length > MAX_QUERY_CHARS) {
      state.errorCode = "invalid";
      state.errorMessage =
        query.length === 0
          ? "Saisissez un terme de recherche avant de valider."
          : "Requête trop longue (200 caractères maximum).";
      state.notice = state.errorMessage;
      emit();
      return { ok: false, code: "invalid" };
    }

    const opSearch = ++searchEpoch;
    state.busy = true;
    state.lastQuery = query;
    state.errorCode = null;
    state.errorMessage = null;
    state.notice = "Recherche en cours pour « " + query + " »…";
    emit();

    try {
      const page = await client.search(query, cursor);
      if (opSearch !== searchEpoch) {
        return { dropped: true };
      }
      state.busy = false;
      state.searchResults = cursor === null ? page.items.slice() : state.searchResults.concat(page.items);
      state.searchNext = page.next;
      state.notice =
        state.searchResults.length + " résultat(s) affiché(s) pour « " + query + " ».";
      emit();
      return { ok: true, items: state.searchResults.slice(), next: state.searchNext };
    } catch (err) {
      if (opSearch !== searchEpoch) {
        return { dropped: true };
      }
      const code = applyError(err);
      emit();
      return { ok: false, code };
    }
  }

  async function selectTrack(track, bounds = null) {
    if (!track || typeof track.trackRef !== "string") {
      applyError("invalid");
      emit();
      return { ok: false, code: "invalid" };
    }
    if (track.availability === "unavailable") {
      state.errorCode = "unavailable";
      state.errorMessage = errorMessageFor("unavailable");
      state.notice = "Titre indisponible : " + track.title + ".";
      emit();
      return { ok: false, code: "unavailable" };
    }
    const opSelect = ++selectEpoch;
    state.errorCode = null;
    state.errorMessage = null;
    state.notice = "Ouverture de « " + track.title + " »…";
    emit();

    try {
      await client.select(track.trackRef, bounds);
      if (opSelect !== selectEpoch) {
        return { dropped: true };
      }
      state.selectedTrack = { ...track };
      state.notice = "Lecture de « " + track.title + " ».";
      emit();
      return { ok: true };
    } catch (err) {
      if (opSelect !== selectEpoch) {
        return { dropped: true };
      }
      const code = applyError(err);
      emit();
      return { ok: false, code };
    }
  }

  async function closePlayer() {
    const opSelect = ++selectEpoch;
    state.selectedTrack = null;
    state.errorCode = null;
    state.errorMessage = null;
    state.notice = "Zone lecteur libérée.";
    emit();

    try {
      await client.closePlayer();
      return { ok: true };
    } catch (err) {
      if (opSelect !== selectEpoch) {
        return { dropped: true };
      }
      const code = normalizeErrorCode(err);
      state.notice = "Zone lecteur libérée. " + errorMessageFor(code);
      emit();
      return { ok: false, code };
    }
  }

  return Object.freeze({
    getSnapshot,
    search,
    selectTrack,
    closePlayer,
  });
}

function mountStudioUi() {
  const main = document.getElementById("studio-main");
  if (!main) {
    return;
  }

  const uiState = {
    source: "home", // "home" | "history" | "youtube" | "settings"
    historyTab: "recent", // "recent" | "favorites" | "playlists"
    libraryFilter: "",
    activePersonalPlaylistId: null,
    renamingPersonalPlaylistId: null,
    playlistFilter: "",
    playlistSort: "order",
    view: "library", // "library" | "listening"
    localTracks: [],
    localQuery: "",
    audioQuality: "auto",
    playback: null,
    pollTimer: null,
    seeking: false,
    lyricsTrackRef: null,
    lyrics: null,
    activeLyricIdx: -1,
    lyricsFollowLive: true,
    lyricsProgrammaticScrollUntil: 0,
    localTrack: null, // piste sélectionnée localement (aucune fenêtre vidéo ouverte)
    localOriginLabel: "",
    queueCollapsed: true,
    pendingFocusKey: null,
    artistQuery: "",
    artistLoading: false,
    artistData: null,
    artistError: "",
    activeAlbum: null,
    failedTrackRef: null,
    trends: { items: [], loading: false, error: "", loaded: false },
  };

  const els = {
    main,
    searchForm: document.getElementById("search-form"),
    searchInput: document.getElementById("search-input"),
    searchSubmit: document.getElementById("search-submit"),
    navBackBtn: document.getElementById("nav-back-btn"),
    navForwardBtn: document.getElementById("nav-forward-btn"),
    liveStatus: document.getElementById("live-status"),
    queueToggle: document.getElementById("queue-toggle"),
    queueToggleLabel: document.getElementById("queue-toggle-label"),
    queueOpenBtn: document.getElementById("queue-open-btn"),
    queueOpenLabel: document.getElementById("queue-open-label"),
    listeningQueueBtn: document.getElementById("listening-queue-btn"),
    listeningQueueLabel: document.getElementById("listening-queue-label"),
    viewBackBtn: document.getElementById("view-back-btn"),
    transportOpenListening: document.getElementById("transport-open-listening"),
    transportExpandBtn: document.getElementById("transport-expand-btn"),
    transportTitle: document.getElementById("transport-title"),
    transportArtist: document.getElementById("transport-artist"),
    transportShuffle: document.getElementById("transport-shuffle"),
    transportPrev: document.getElementById("transport-prev"),
    transportPlay: document.getElementById("transport-play"),
    transportNext: document.getElementById("transport-next"),
    transportRepeat: document.getElementById("transport-repeat"),
    transportSeek: document.getElementById("transport-seek"),
    transportTimeCurrent: document.getElementById("transport-time-current"),
    transportTimeTotal: document.getElementById("transport-time-total"),
    transportMute: document.getElementById("transport-mute"),
    transportVolume: document.getElementById("transport-volume"),
    sourceHomeBtn: document.getElementById("source-home-btn"),
    sourceLocalBtn: document.getElementById("source-local-btn"),
    sourceHistoryBtn: document.getElementById("source-history-btn"),
    sourceYtBtn: document.getElementById("source-yt-btn"),
    sourceSettingsBtn: document.getElementById("source-settings-btn"),
    importFilesBtn: document.getElementById("import-files-btn"),
    importFolderBtn: document.getElementById("import-folder-btn"),
    openOfficialBtn: document.getElementById("open-official-btn"),
    lyricsPanel: document.getElementById("listening-lyrics-panel"),
    lyricsSourceBadge: document.getElementById("lyrics-source-badge"),
    lyricsBody: document.getElementById("lyrics-body"),
    lyricsFollowBtn: document.getElementById("lyrics-follow-btn"),
    lyricsImportBtn: document.getElementById("lyrics-import-btn"),
    lyricsFileInput: document.getElementById("lyrics-file-input"),
    stageUpNext: document.getElementById("stage-up-next"),
    stageUpNextTitle: document.getElementById("stage-up-next-title"),
    stageUpNextArtist: document.getElementById("stage-up-next-artist"),
    listeningUpNext: document.getElementById("listening-up-next"),
    listeningUpNextTitle: document.getElementById("listening-up-next-title"),
    listeningUpNextArtist: document.getElementById("listening-up-next-artist"),
    playlistsPanel: document.getElementById("playlists-panel"),
    playerSlot: document.getElementById("player-slot"),
    playerSlotThumb: document.getElementById("player-slot-thumb"),
    playerSlotEyebrow: document.getElementById("player-slot-eyebrow"),
    playerSlotTitle: document.getElementById("player-slot-title"),
    playerSlotChannel: document.getElementById("player-slot-channel"),
    playerMetaNote: document.getElementById("player-meta-note"),
    playerClose: document.getElementById("player-close"),
    playerEmbedMount: document.getElementById("player-embed-mount"),
    catalogPanel: document.getElementById("catalog-panel"),
    catalogHeading: document.getElementById("catalog-heading"),
    catalogCount: document.getElementById("catalog-count"),
    catalogBody: document.getElementById("catalog-body"),
    queuePanel: document.getElementById("queue-panel"),
    queueCount: document.getElementById("queue-count"),
    queueBody: document.getElementById("queue-body"),
    queueNextAction: document.querySelector(".js-queue-next-action"),
    queueSkipLink: document.querySelector('.skip-link[href="#queue-panel"]'),
  };

  const client = createStudioClient();
  const queue = createSessionQueue();
  const playlists = createPlaylistsController(queue, () => renderAll(controller.getSnapshot()));
  const libraryStore = createLibraryStore();
  const personalPlaylists = createPersonalPlaylistsStore();
  let playback = null;
  const controller = createStudioController(client, (snapshot) => renderAll(snapshot));
  let lastSessionSaveMs = 0;
  function persistSession(force = false) {
    const wall = Date.now();
    if (!force && wall - lastSessionSaveMs < 3000) {
      return;
    }
    lastSessionSaveMs = wall;
    const pbState = playback ? playback.getState() : null;
    const qEntries = queue.snapshot().entries;
    const activeId = (pbState && pbState.currentEntryId) || playlists.getSnapshot().currentEntryId;
    const queueIndex = activeId ? qEntries.findIndex((e) => e && e.entryId === activeId) : -1;
    libraryStore.saveSession({
      currentTrack: (pbState && pbState.currentTrack) || uiState.localTrack || null,
      positionMs: (uiState.playback && Number.isFinite(uiState.playback.positionMs))
        ? uiState.playback.positionMs
        : 0,
      queueEntries: qEntries.map((e) => e.track),
      queueIndex: queueIndex >= 0 ? queueIndex : null,
      shuffle: Boolean(pbState && pbState.shuffle),
      repeat: (pbState && pbState.repeat) || "off",
      volume: (uiState.playback && Number.isFinite(uiState.playback.volume))
        ? uiState.playback.volume
        : 1,
    });
  }

  playback = createPlaybackController({
    queue,
    playlists,
    selectTrack: async (track) => {
      const res = await controller.selectTrack(track);
      if (res && res.ok) {
        uiState.failedTrackRef = null;
        if (els.openOfficialBtn) {
          els.openOfficialBtn.hidden = true;
        }
      } else if (
        res &&
        (res.code === "player" || res.code === "unavailable") &&
        track &&
        typeof track.trackRef === "string"
      ) {
        uiState.failedTrackRef = track.trackRef;
        if (els.openOfficialBtn) {
          els.openOfficialBtn.hidden = false;
        }
      }
      return res;
    },
    playerControl: (action, value) => client.playerControl(action, value),
    onTrackSelected: (track, originLabel) => {
      uiState.localTrack = { ...track };
      uiState.localOriginLabel = originLabel || "Depuis la file";
      persistSession(true);
      ensurePolling();
      client.playerState().then(applyPlaybackState).catch(() => {});
    },
    onQualifiedPlay: (track) => {
      libraryStore.recordPlay(track);
      if (uiState.source === "home" || uiState.source === "history") {
        renderAll(controller.getSnapshot());
      }
    },
    onNotice: (message) => {
      els.liveStatus.textContent = message;
    },
    onChange: () => {
      syncTransportNextButton();
      syncTransportPrevButton();
      persistSession(true);
    },
  });

  function syncTransportNextButton() {
    if (!els.transportNext) {
      return;
    }
    const hasNext = playback
      ? playback.getState().hasNext
      : playlists.peekNextCandidate() !== null;
    els.transportNext.disabled = !hasNext;
    els.transportNext.setAttribute(
      "aria-label",
      hasNext ? "Passer au titre suivant de la file" : "Aucun titre suivant dans la file"
    );
  }

  function syncTransportPrevButton() {
    if (!els.transportPrev) {
      return;
    }
    const caps = (uiState.playback && uiState.playback.capabilities) || {};
    const hasHistory = Boolean(playback && playback.getState().hasPrevious);
    const canPrev = hasHistory || Boolean(caps.previous);
    els.transportPrev.disabled = !canPrev;
    els.transportPrev.setAttribute(
      "aria-label",
      canPrev ? "Titre précédent" : "Titre précédent (indisponible pour cette source)"
    );
  }

  function createPlaylistIcon() {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("class", "playlist-icon");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("width", "18");
    svg.setAttribute("height", "18");
    svg.setAttribute("aria-hidden", "true");
    svg.setAttribute("focusable", "false");
    const path = document.createElementNS(ns, "path");
    path.setAttribute("d", "M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0Zm11-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0Z");
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "1.75");
    path.setAttribute("stroke-linecap", "round");
    path.setAttribute("stroke-linejoin", "round");
    svg.appendChild(path);
    return svg;
  }

  function setView(nextView) {
    const target = nextView === "listening" ? "listening" : "library";
    if (uiState.view === target) {
      return;
    }
    uiState.view = target;
    els.main.setAttribute("data-view", target);
    document.body.setAttribute("data-view", target);
    if (target === "listening" && els.viewBackBtn) {
      els.viewBackBtn.focus();
    } else if (target === "library" && els.transportExpandBtn) {
      els.transportExpandBtn.focus();
    }
    syncQueueLayout();
  }

  function selectTrackLocally(track, originLabel) {
    if (!track || track.availability === "unavailable") {
      els.liveStatus.textContent = track
        ? "Titre indisponible : " + track.title + "."
        : "Titre indisponible.";
      return { ok: false };
    }
    uiState.localTrack = { ...track };
    uiState.localOriginLabel = typeof originLabel === "string" ? originLabel : "";
    els.liveStatus.textContent =
      "« " + track.title + " » sélectionné. Lecture audio indisponible pour cette source.";
    renderAll(controller.getSnapshot());
    return { ok: true };
  }

  function closeLocalPlayer() {
    uiState.localTrack = null;
    uiState.localOriginLabel = "";
    if (uiState.view === "listening") {
      uiState.view = "library";
      els.main.setAttribute("data-view", "library");
      document.body.setAttribute("data-view", "library");
    }
    if (uiState.playback && uiState.playback.activeProvider === "youtube_music") {
      stopPolling();
      controller.closePlayer();
    } else if (uiState.playback && uiState.playback.activeProvider === "local") {
      stopPolling();
      client.playerControl("pause").then(applyPlaybackState).catch(() => {});
    }
    els.liveStatus.textContent = "Scène libérée.";
    renderAll(controller.getSnapshot());
    if (els.playerSlot) {
      els.playerSlot.focus();
    }
  }

  function syncQueueLayout() {
    if (
      uiState.queueCollapsed &&
      els.queuePanel &&
      document.activeElement &&
      els.queuePanel.contains(document.activeElement)
    ) {
      if (els.queueOpenBtn) {
        els.queueOpenBtn.focus();
      }
    }
    const qCount = queue.snapshot().entries.length;
    const isCompact = window.innerWidth <= COMPACT_BREAKPOINT;
    const expanded = uiState.queueCollapsed ? "false" : "true";
    els.main.setAttribute("data-queue-collapsed", uiState.queueCollapsed ? "true" : "false");
    els.main.setAttribute("data-view", uiState.view);
    document.body.setAttribute("data-view", uiState.view);

    const footerLabel = uiState.queueCollapsed ? "Afficher la file" : "Masquer la file";
    els.queueToggle.setAttribute("aria-expanded", expanded);
    if (els.queueToggleLabel) {
      els.queueToggleLabel.textContent = footerLabel;
    } else {
      els.queueToggle.textContent = footerLabel;
    }

    const topLabel = uiState.queueCollapsed
      ? isCompact
        ? qCount > 0 ? "File · " + qCount : "File"
        : qCount > 0 ? "Afficher la file (" + qCount + ")" : "Afficher la file"
      : "Masquer la file";

    if (els.queueOpenBtn) {
      els.queueOpenBtn.setAttribute("aria-expanded", expanded);
    }
    if (els.queueOpenLabel) {
      els.queueOpenLabel.textContent = topLabel;
    }
    if (els.listeningQueueBtn) {
      els.listeningQueueBtn.setAttribute("aria-expanded", expanded);
    }
    if (els.listeningQueueLabel) {
      els.listeningQueueLabel.textContent = topLabel;
    }

    updateUpNextPreviews();
  }

  function updateUpNextPreviews() {
    const candidate = playlists.peekNextCandidate();
    const showPreview = Boolean(candidate && uiState.queueCollapsed);
    if (els.stageUpNext) {
      els.stageUpNext.hidden = !showPreview;
      if (showPreview) {
        els.stageUpNextTitle.textContent = candidate.track.title;
        els.stageUpNextArtist.textContent = stripTrailingTopic(candidate.track.channel || "");
      }
    }
    if (els.listeningUpNext) {
      els.listeningUpNext.hidden = !showPreview;
      if (showPreview) {
        els.listeningUpNextTitle.textContent = candidate.track.title;
        els.listeningUpNextArtist.textContent = stripTrailingTopic(candidate.track.channel || "");
      }
    }
  }

  function renderPlayerSlot(snapshot) {
    const activeTrack = uiState.localTrack || snapshot.selectedTrack;
    refreshCover(activeTrack);
    if (!activeTrack) {
      const closeHadFocus = document.activeElement === els.playerClose;
      els.playerSlot.setAttribute("data-has-track", "false");
      els.main.setAttribute("data-has-track", "false");
      if (els.playerSlotThumb) {
        clearChildren(els.playerSlotThumb);
        els.playerSlotThumb.hidden = true;
      }
      els.playerSlotEyebrow.hidden = true;
      els.playerSlotEyebrow.textContent = "Titre sélectionné";
      els.playerSlotTitle.textContent = "On écoute quoi\u202f?";
      els.playerSlotChannel.hidden = false;
      els.playerSlotChannel.textContent = "Recherchez un titre ou choisissez une playlist.";
      if (els.transportTitle) {
        els.transportTitle.textContent = "Aucun titre";
      }
      if (els.transportArtist) {
        els.transportArtist.textContent = "";
      }
      els.playerClose.disabled = true;
      els.playerClose.hidden = true;
      if (closeHadFocus && els.playerSlot) {
        els.playerSlot.focus();
      }
      updateUpNextPreviews();
      return;
    }

    els.playerSlot.setAttribute("data-has-track", "true");
    els.main.setAttribute("data-has-track", "true");
    if (els.playerSlotThumb) {
      clearChildren(els.playerSlotThumb);
      const thumbNode = createThumb(activeTrack.thumbnail, "thumb-stage");
      if (thumbNode) {
        els.playerSlotThumb.appendChild(thumbNode);
        els.playerSlotThumb.hidden = false;
      } else {
        els.playerSlotThumb.hidden = true;
      }
    }
    els.playerSlotEyebrow.hidden = false;
    els.playerSlotEyebrow.textContent = uiState.localOriginLabel
      ? uiState.localOriginLabel
      : "Titre sélectionné";
    els.playerSlotTitle.textContent = activeTrack.title;
    const rawChannel = typeof activeTrack.channel === "string"
      ? activeTrack.channel.trim()
      : "";
    const channel = stripTrailingTopic(rawChannel);
    els.playerSlotChannel.hidden = channel.length === 0;
    els.playerSlotChannel.textContent = channel;
    if (els.transportTitle) {
      els.transportTitle.textContent = activeTrack.title;
    }
    if (els.transportArtist) {
      els.transportArtist.textContent = channel;
    }
    els.playerClose.disabled = false;
    els.playerClose.hidden = false;
    updateUpNextPreviews();
  }

  function loadTrends() {
    const trends = uiState.trends;
    if (trends.loading) return;
    trends.loading = true;
    trends.error = "";
    client
      .musicTrends("FR")
      .then((page) => {
        trends.items = page.items;
      })
      .catch((err) => {
        trends.error = errorMessageFor(err);
      })
      .finally(() => {
        trends.loading = false;
        trends.loaded = true;
        if (uiState.source === "home") renderCatalog(controller.getSnapshot());
      });
  }

  function captureContainerFocus(container) {
    const active = document.activeElement;
    if (!container || !active || !container.contains(active)) {
      return null;
    }
    return {
      trackRef: active.getAttribute("data-track-ref"),
      trackIndex: active.getAttribute("data-track-index"),
      queueTrackIndex: active.getAttribute("data-queue-track-index"),
      pagination: active.classList.contains("pagination-btn"),
      stateAction: active.classList.contains("btn-text-action"),
    };
  }

  function restoreCatalogFocus(saved) {
    if (!saved || !els.catalogBody) {
      return;
    }
    let target = null;
    if (saved.queueTrackIndex !== null) {
      const qBtns = els.catalogBody.querySelectorAll(".track-queue-btn");
      for (const btn of qBtns) {
        if (btn.getAttribute("data-queue-track-index") === saved.queueTrackIndex && !btn.disabled) {
          target = btn;
          break;
        }
      }
    }
    if (!target && (saved.trackIndex !== null || saved.trackRef)) {
      const mains = Array.from(els.catalogBody.querySelectorAll(".track-main"));
      target =
        mains.find(
          (btn) =>
            !btn.disabled &&
            saved.trackIndex !== null &&
            btn.getAttribute("data-track-index") === saved.trackIndex &&
            (!saved.trackRef || btn.getAttribute("data-track-ref") === saved.trackRef)
        ) ||
        mains.find(
          (btn) => !btn.disabled && saved.trackRef && btn.getAttribute("data-track-ref") === saved.trackRef
        ) ||
        mains.find((btn) => !btn.disabled) ||
        null;
    }
    if (!target && saved.pagination) {
      const more = els.catalogBody.querySelector(".pagination-btn:not(:disabled)");
      if (more) {
        target = more;
      } else {
        const mains = Array.from(els.catalogBody.querySelectorAll(".track-main:not(:disabled)"));
        target = mains.length > 0 ? mains[mains.length - 1] : null;
      }
    }
    if (!target) {
      target =
        els.catalogBody.querySelector("button:not(:disabled)") || els.catalogPanel;
    }
    if (target) {
      target.focus();
    }
  }

  function addToQueue(track) {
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
    renderQueue();
    els.liveStatus.textContent = "Ajouté à la file : " + track.title + ".";
  }

  function formatMs(ms) {
    if (!Number.isFinite(ms) || ms <= 0) {
      return "0:00";
    }
    const totalSec = Math.floor(ms / 1000);
    const minutes = Math.floor(totalSec / 60);
    const seconds = totalSec % 60;
    return minutes + ":" + String(seconds).padStart(2, "0");
  }

  function stopPolling() {
    if (uiState.pollTimer !== null) {
      clearInterval(uiState.pollTimer);
      uiState.pollTimer = null;
    }
  }

  function ensurePolling() {
    if (uiState.pollTimer !== null) {
      return;
    }
    uiState.pollTimer = setInterval(async () => {
      try {
        const pb = await client.playerState();
        applyPlaybackState(pb);
        if (pb.status !== "playing" && pb.status !== "loading" && pb.activeProvider !== "youtube_music") {
          stopPolling();
        }
      } catch (_err) {
        stopPolling();
      }
    }, 250);
  }

  async function loadLyricsForTrack(trackRef) {
    if (!trackRef || uiState.lyricsTrackRef === trackRef) {
      return;
    }
    uiState.lyricsTrackRef = trackRef;
    uiState.lyrics = null;
    uiState.activeLyricIdx = -1;
    renderLyrics(0);
    try {
      const data = await client.localLyrics(trackRef);
      if (uiState.lyricsTrackRef !== trackRef) {
        return;
      }
      uiState.lyrics = data && Array.isArray(data.lines) && data.lines.length > 0 ? data : null;
      renderLyrics(uiState.playback ? uiState.playback.positionMs : 0);
    } catch (_err) {
      if (uiState.lyricsTrackRef === trackRef) {
        uiState.lyrics = null;
        renderLyrics(0);
      }
    }
  }

  function renderLyrics(positionMs) {
    if (!els.lyricsPanel || !els.lyricsBody) {
      return;
    }
    const hasLyrics = Boolean(uiState.lyrics && uiState.lyrics.lines.length > 0);
    els.main.setAttribute("data-has-lyrics", hasLyrics ? "true" : "false");
    els.lyricsPanel.hidden = !hasLyrics;
    if (!hasLyrics) {
      clearChildren(els.lyricsBody);
      return;
    }
    const isSynced =
      uiState.lyrics.format === "lrc" ||
      uiState.lyrics.format === "enhanced_lrc" ||
      uiState.lyrics.format === "ttml" ||
      uiState.lyrics.format === "ttml_word";
    if (els.lyricsSourceBadge) {
      els.lyricsSourceBadge.textContent =
        uiState.lyrics.format === "enhanced_lrc" || uiState.lyrics.format === "ttml_word"
          ? "Paroles mot à mot"
          : isSynced
            ? "Paroles synchronisées"
            : "Paroles";
    }

    if (els.lyricsBody.childElementCount !== uiState.lyrics.lines.length) {
      clearChildren(els.lyricsBody);
      uiState.lyrics.lines.forEach((line, idx) => {
        const btn = el("button", "lyric-line");
        btn.type = "button";
        btn.setAttribute("data-lyric-idx", String(idx));
        if (line.voice) {
          btn.setAttribute("data-voice", String(line.voice));
        }
        if (Array.isArray(line.words) && line.words.length > 0) {
          line.words.forEach((w, wIdx) => {
            if (wIdx > 0) btn.appendChild(document.createTextNode(" "));
            const span = el("span", "lyric-word", w.text);
            if (Number.isFinite(w.timeMs)) {
              span.setAttribute("data-word-ms", String(w.timeMs));
            }
            btn.appendChild(span);
          });
        } else {
          btn.textContent = line.text || "♪";
        }
        const canSeek =
          isSynced &&
          Number.isFinite(line.timeMs) &&
          uiState.playback &&
          uiState.playback.capabilities &&
          uiState.playback.capabilities.seek;
        btn.disabled = !canSeek;
        if (canSeek) {
          btn.addEventListener("click", async () => {
            try {
              const pb = await client.playerControl("seek", line.timeMs);
              applyPlaybackState(pb);
            } catch (_err) {
              // Ignoré si source ne supporte pas le seek
            }
          });
        }
        els.lyricsBody.appendChild(btn);
      });
      uiState.activeLyricIdx = -1;
    }

    if (!isSynced) {
      return;
    }
    let nextActive = -1;
    for (let i = 0; i < uiState.lyrics.lines.length; i += 1) {
      const t = uiState.lyrics.lines[i].timeMs;
      if (Number.isFinite(t) && t <= positionMs + 80) {
        nextActive = i;
      } else {
        break;
      }
    }
    if (nextActive === uiState.activeLyricIdx) {
      return;
    }
    uiState.activeLyricIdx = nextActive;
    const nodes = els.lyricsBody.querySelectorAll(".lyric-line");
    nodes.forEach((node, idx) => {
      node.setAttribute("data-active", idx === nextActive ? "true" : "false");
      node.setAttribute("data-past", nextActive >= 0 && idx < nextActive ? "true" : "false");
    });
    if (nextActive >= 0 && nodes[nextActive] && uiState.view === "listening" && uiState.lyricsFollowLive) {
      const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
      uiState.lyricsProgrammaticScrollUntil = Date.now() + 650;
      nodes[nextActive].scrollIntoView({
        behavior: reduced ? "auto" : "smooth",
        block: "center",
      });
    }
    if (els.lyricsFollowBtn) {
      els.lyricsFollowBtn.hidden = uiState.lyricsFollowLive || !isSynced;
    }
  }

  let lastCover;
  function refreshCover(track) {
    const src = track && track.thumbnail;
    if (src === lastCover) return;
    lastCover = src;
    const cover = document.getElementById("mini-cover");
    cover.replaceChildren(createThumb(src, "mini-image") || createPlaylistIcon());
  }
  function applyPlaybackState(pb) {
    if (!pb || typeof pb !== "object") {
      return;
    }
    const prevRef = uiState.playback && uiState.playback.currentTrack ? uiState.playback.currentTrack.trackRef : null;
    uiState.playback = pb;
    const caps = pb.capabilities || {};

    if (pb.currentTrack && (pb.activeProvider === "local" || pb.activeProvider === "youtube_music")) {
      const t = pb.currentTrack;
      const isYtm = pb.activeProvider === "youtube_music";
      const prevTrack = uiState.localTrack;
      const keepPrev = isYtm && prevTrack && (!t.title || t.title.trim().length === 0);
      const nextTitle = keepPrev ? prevTrack.title : (t.title || (prevTrack ? prevTrack.title : "YouTube Music"));
      const nextArtist = t.artist && t.artist.trim().length > 0
        ? t.artist
        : (keepPrev || isYtm) && prevTrack
          ? (prevTrack.artist || prevTrack.channel || "")
          : "";
      const currentThumb = t.thumbnail || (prevTrack ? prevTrack.thumbnail : null);
      const prevTrackId =
        prevTrack && (keepPrev || prevTrack.trackRef === t.trackRef) && prevTrack.trackId
          ? prevTrack.trackId
          : null;
      const resolvedTrackId = t.trackId || prevTrackId;
      uiState.localTrack = {
        trackRef: t.trackRef,
        ...(resolvedTrackId ? { trackId: resolvedTrackId } : {}),
        provider: pb.activeProvider,
        title: nextTitle,
        channel: nextArtist,
        artist: nextArtist,
        album: t.album || "",
        thumbnail: currentThumb,
        availability: t.availability || "candidate",
      };
      refreshCover(isYtm ? uiState.localTrack : t);
      uiState.localOriginLabel = t.album
        ? t.album
        : isYtm
          ? "YouTube Music"
          : t.format
            ? "Local · " + t.format
            : "Musique locale";
      if (!isYtm && prevRef !== t.trackRef) {
        loadLyricsForTrack(t.trackRef);
      } else if (isYtm) {
        uiState.lyricsTrackRef = null;
        uiState.lyrics = null;
      }
      if (prevRef !== t.trackRef) {
        renderCatalog(controller.getSnapshot());
        renderQueue();
      }
    }

    const isPlaying = pb.status === "playing";
    const isLoading = pb.status === "loading";
    if (isPlaying || isLoading || pb.activeProvider === "youtube_music") {
      ensurePolling();
    }

    if (els.transportPlay) {
      els.transportPlay.disabled = !caps.playPause;
      els.transportPlay.setAttribute(
        "aria-label",
        caps.playPause ? (isPlaying ? "Pause" : "Lecture") : "Lecture audio indisponible pour cette source"
      );
      clearChildren(els.transportPlay);
      const ns = "http://www.w3.org/2000/svg";
      const svg = document.createElementNS(ns, "svg");
      svg.setAttribute("viewBox", "0 0 24 24");
      svg.setAttribute("width", "24");
      svg.setAttribute("height", "24");
      svg.setAttribute("aria-hidden", "true");
      svg.setAttribute("focusable", "false");
      if (isPlaying) {
        const r1 = document.createElementNS(ns, "rect");
        r1.setAttribute("x", "6.5");
        r1.setAttribute("y", "5");
        r1.setAttribute("width", "4");
        r1.setAttribute("height", "14");
        r1.setAttribute("rx", "1");
        r1.setAttribute("fill", "currentColor");
        const r2 = document.createElementNS(ns, "rect");
        r2.setAttribute("x", "13.5");
        r2.setAttribute("y", "5");
        r2.setAttribute("width", "4");
        r2.setAttribute("height", "14");
        r2.setAttribute("rx", "1");
        r2.setAttribute("fill", "currentColor");
        svg.appendChild(r1);
        svg.appendChild(r2);
      } else {
        const p = document.createElementNS(ns, "path");
        p.setAttribute("d", "M8 5.5v13l10.5-6.5L8 5.5Z");
        p.setAttribute("fill", "currentColor");
        svg.appendChild(p);
      }
      els.transportPlay.appendChild(svg);
    }

    syncTransportPrevButton();
    syncTransportNextButton();
    if (playback) {
      playback.handlePlaybackSnapshot(pb);
    }
    if (pb.status === "playing") {
      persistSession(false);
    }
    if (els.transportShuffle) {
      const shuf = Boolean(playback && playback.getState().shuffle);
      els.transportShuffle.disabled = false;
      els.transportShuffle.setAttribute("aria-pressed", shuf ? "true" : "false");
      els.transportShuffle.setAttribute(
        "aria-label",
        shuf ? "Désactiver la lecture aléatoire de la file" : "Activer la lecture aléatoire de la file"
      );
    }
    if (els.transportRepeat) {
      const rep = (playback && playback.getState().repeat) || "off";
      els.transportRepeat.disabled = false;
      els.transportRepeat.setAttribute("data-repeat", rep);
      const repeatLabel =
        rep === "one"
          ? "Répétition du titre activée"
          : rep === "all"
            ? "Répétition de la file activée"
            : "Répétition désactivée";
      els.transportRepeat.setAttribute("aria-label", repeatLabel);
    }
    if (els.transportMute) {
      els.transportMute.disabled = !caps.volume;
      els.transportMute.setAttribute(
        "aria-label",
        caps.volume ? (pb.muted ? "Réactiver le son" : "Couper le son") : "Couper le son (indisponible pour cette source)"
      );
    }
    if (els.transportVolume) {
      els.transportVolume.disabled = !caps.volume;
      if (caps.volume && Number.isFinite(pb.volume)) {
        els.transportVolume.value = String(Math.round((pb.muted ? 0 : pb.volume) * 100));
      }
    }
    if (els.transportSeek) {
      els.transportSeek.disabled = !(caps.seek && pb.durationMs > 0);
      if (!uiState.seeking) {
        els.transportSeek.max = String(pb.durationMs > 0 ? Math.floor(pb.durationMs) : 100);
        els.transportSeek.value = String(Math.min(Math.floor(pb.positionMs || 0), pb.durationMs || 0));
      }
    }
    if (els.transportTimeCurrent) {
      els.transportTimeCurrent.textContent = pb.durationMs > 0 ? formatMs(pb.positionMs || 0) : "--:--";
    }
    if (els.transportTimeTotal) {
      els.transportTimeTotal.textContent = pb.durationMs > 0 ? formatMs(pb.durationMs) : "--:--";
    }
    if (els.playerMetaNote) {
      const isYtm = pb.activeProvider === "youtube_music";
      els.playerMetaNote.textContent = !pb.currentTrack
        ? "Aucun titre en lecture"
        : caps.playPause
          ? isYtm
            ? pb.errorCode
              ? errorMessageFor(pb.errorCode)
              : isPlaying ? "Lecture en cours" : isLoading ? "Chargement…" : "En pause"
            : isPlaying ? "Lecture audio locale active" : "Audio local en pause"
          : "Lecture audio indisponible pour cette source";
    }

    renderLyrics(pb.positionMs || 0);
    renderPlayerSlot(controller.getSnapshot());
  }

  const navHistory = createNavHistory({
    source: uiState.source,
    historyTab: uiState.historyTab,
    activePersonalPlaylistId: uiState.activePersonalPlaylistId,
    artistQuery: uiState.artistQuery,
    libraryFilter: uiState.libraryFilter,
    scrollTop: 0,
  });
  let restoringNavHistory = false;

  function syncNavHistoryButtons() {
    if (els.navBackBtn) {
      els.navBackBtn.disabled = !navHistory.canBack();
    }
    if (els.navForwardBtn) {
      els.navForwardBtn.disabled = !navHistory.canForward();
    }
  }

  function snapshotNavState() {
    if (restoringNavHistory) return;
    navHistory.updateCurrentMeta({
      scrollTop: els.catalogBody ? els.catalogBody.scrollTop : 0,
      libraryFilter: uiState.libraryFilter,
    });
    navHistory.push({
      source: uiState.source,
      historyTab: uiState.historyTab,
      activePersonalPlaylistId: uiState.activePersonalPlaylistId,
      artistQuery: uiState.artistQuery,
      libraryFilter: uiState.libraryFilter,
      scrollTop: 0,
    });
    syncNavHistoryButtons();
  }

  function restoreNavEntry(entry) {
    if (!entry) return;
    restoringNavHistory = true;
    try {
      setView("library");
      uiState.source = entry.source;
      uiState.historyTab = entry.historyTab;
      uiState.activePersonalPlaylistId = entry.activePersonalPlaylistId;
      uiState.libraryFilter = entry.libraryFilter || "";
      if (entry.source === "artist" && entry.artistQuery && entry.artistQuery !== uiState.artistQuery) {
        openArtist(entry.artistQuery, { skipHistory: true });
      } else {
        syncSourceNav();
        renderCatalog(controller.getSnapshot());
      }
      if (els.catalogBody) {
        els.catalogBody.scrollTop = entry.scrollTop || 0;
      }
    } finally {
      restoringNavHistory = false;
      syncNavHistoryButtons();
    }
  }

  if (els.navBackBtn) {
    els.navBackBtn.addEventListener("click", () => {
      navHistory.updateCurrentMeta({
        scrollTop: els.catalogBody ? els.catalogBody.scrollTop : 0,
        libraryFilter: uiState.libraryFilter,
      });
      const prev = navHistory.back();
      restoreNavEntry(prev);
    });
  }
  if (els.navForwardBtn) {
    els.navForwardBtn.addEventListener("click", () => {
      navHistory.updateCurrentMeta({
        scrollTop: els.catalogBody ? els.catalogBody.scrollTop : 0,
        libraryFilter: uiState.libraryFilter,
      });
      const next = navHistory.forward();
      restoreNavEntry(next);
    });
  }

  function openCollection(tab) {
    setView("library");
    uiState.historyTab = tab;
    uiState.activePersonalPlaylistId = null;
    uiState.playlistFilter = "";
    uiState.playlistSort = "order";
    uiState.libraryFilter = "";
    uiState.source = "history";
    snapshotNavState();
    syncSourceNav();
    renderHistoryCatalog();
  }

  const favoritesNav = document.getElementById("source-favorites-btn");
  const personalNav = document.getElementById("source-personal-btn");
  favoritesNav.addEventListener("click", () => openCollection("favorites"));
  personalNav.addEventListener("click", () => openCollection("playlists"));
  document.querySelector(".source-nav").addEventListener("click", () => setView("library"), true);

  function syncSourceNav() {
    els.main.dataset.page = uiState.source;
    favoritesNav.setAttribute("aria-current", String(uiState.source === "history" && uiState.historyTab === "favorites"));
    personalNav.setAttribute("aria-current", String(uiState.source === "history" && uiState.historyTab === "playlists"));
    if (els.sourceHomeBtn) {
      els.sourceHomeBtn.setAttribute("aria-current", uiState.source === "home" ? "true" : "false");
    }
    if (els.sourceLocalBtn) {
      els.sourceLocalBtn.setAttribute("aria-current", uiState.source === "local" ? "true" : "false");
    }
    if (els.sourceHistoryBtn) {
      els.sourceHistoryBtn.setAttribute("aria-current", uiState.source === "history" && uiState.historyTab === "recent" ? "true" : "false");
    }
    if (els.sourceYtBtn) {
      els.sourceYtBtn.setAttribute("aria-current", uiState.source === "youtube" ? "true" : "false");
    }
    if (els.sourceSettingsBtn) {
      els.sourceSettingsBtn.setAttribute("aria-current", uiState.source === "settings" ? "true" : "false");
    }
    const showImport = uiState.source === "local";
    if (els.importFilesBtn) {
      els.importFilesBtn.hidden = !showImport;
    }
    if (els.importFolderBtn) {
      els.importFolderBtn.hidden = !showImport;
    }
    if (els.openOfficialBtn) {
      els.openOfficialBtn.hidden = !uiState.failedTrackRef;
    }
  }

  function renderHomeCatalog(snapshot) {
    clearChildren(els.catalogBody);
    els.catalogHeading.textContent = "Accueil";
    const recentTracks = libraryStore.getRecent(12);
    const favTracks = libraryStore.getFavorites();
    const myPlaylists = personalPlaylists.list();
    const activeTrack = uiState.localTrack || snapshot.selectedTrack || libraryStore.getLastTrack();
    const totalItems =
      myPlaylists.length +
      recentTracks.length +
      favTracks.length +
      (activeTrack ? 1 : 0);
    els.catalogCount.textContent = totalItems > 0 ? String(totalItems) : "";
    els.catalogPanel.setAttribute("aria-busy", "false");

    const welcome = createWelcome({
      hasContent: totalItems > 0,
      explore: () => els.sourceYtBtn.click(),
      collection: openCollection,
    });
    els.catalogBody.appendChild(welcome);

    if (activeTrack) {
      const section = el("section", "home-section resume-section");
      const resumeBtn = el("button", "home-resume-card");
      resumeBtn.type = "button";
      const thumb = createThumb(activeTrack.thumbnail, "thumb-home-resume");
      if (thumb) {
        resumeBtn.appendChild(thumb);
      } else {
        const placeholder = el("span", "home-resume-placeholder");
        placeholder.appendChild(createPlaylistIcon());
        resumeBtn.appendChild(placeholder);
      }
      const meta = el("div", "home-resume-meta");
      meta.appendChild(el("span", "home-resume-title", activeTrack.title));
      if (activeTrack.channel || activeTrack.artist) {
        meta.appendChild(el("span", "home-resume-sub", stripTrailingTopic(activeTrack.artist || activeTrack.channel)));
      }
      resumeBtn.appendChild(meta);
      resumeBtn.appendChild(el("span", "home-resume-cta", uiState.localTrack ? "Écoute" : "Relancer"));
      resumeBtn.addEventListener("click", async () => {
        if (uiState.localTrack && uiState.localTrack.trackRef === activeTrack.trackRef) {
          setView("listening");
          return;
        }
        const entry = playback.ensureInQueue(activeTrack, { position: "next" });
        const res = await playback.selectEntry(activeTrack, {
          entryId: entry ? entry.entryId : null,
          originLabel: "Reprise",
          recordHistory: true,
        });
        if (res && res.ok) {
          setView("listening");
        }
      });
      section.appendChild(resumeBtn);
      welcome.querySelector(".spotlight-copy").appendChild(section);
    }

    if (recentTracks.length > 0) {
      const section = el("section", "home-section");
      const recHeader = el("div", "home-section-head");
      recHeader.appendChild(el("h3", "home-section-title", "Récemment écoutés"));
      if (recentTracks.length > 8) {
        const moreRecBtn = el("button", "home-section-link", "Voir tout");
        moreRecBtn.type = "button";
        moreRecBtn.addEventListener("click", () => {
          uiState.source = "history";
          uiState.historyTab = "recent";
          syncSourceNav();
          renderCatalog(controller.getSnapshot());
        });
        recHeader.appendChild(moreRecBtn);
      }
      section.appendChild(recHeader);
      const grid = el("div", "home-grid");
      recentTracks.slice(0, 8).forEach((entry) => {
        const card = el("button", "home-card");
        card.type = "button";
        const thumb = createThumb(entry.thumbnail, "thumb-home-card");
        if (thumb) {
          card.appendChild(thumb);
        } else {
          const placeholder = el("span", "home-card-placeholder");
          placeholder.appendChild(createPlaylistIcon());
          card.appendChild(placeholder);
        }
        card.appendChild(el("span", "home-card-title", entry.title || "Titre"));
        card.appendChild(el("span", "home-card-sub", stripTrailingTopic(entry.artist || entry.channel || "") || entry.album || "Écoute récente"));
        card.addEventListener("click", async () => {
          const qEntry = playback.ensureInQueue(entry, { position: "next" });
          await playback.selectEntry(entry, {
            entryId: qEntry ? qEntry.entryId : null,
            originLabel: "Historique",
            recordHistory: true,
          });
          renderQueue();
        });
        bindTrackContextMenu(card, entry, { originLabel: "Historique" });
        grid.appendChild(card);
      });
      section.appendChild(grid);
      els.catalogBody.appendChild(section);
    }

    if (myPlaylists.length > 0) {
      const section = el("section", "home-section");
      const plHeader = el("div", "home-section-head");
      plHeader.appendChild(el("h3", "home-section-title", "Vos playlists RMusic"));
      const moreMyPlBtn = el("button", "home-section-link", "Voir tout");
      moreMyPlBtn.type = "button";
      moreMyPlBtn.addEventListener("click", () => {
        uiState.source = "history";
        uiState.historyTab = "playlists";
        uiState.activePersonalPlaylistId = null;
        syncSourceNav();
        renderCatalog(controller.getSnapshot());
      });
      plHeader.appendChild(moreMyPlBtn);
      section.appendChild(plHeader);
      const grid = el("div", "home-grid");
      myPlaylists.slice(0, 8).forEach((pl) => {
        const card = el("button", "home-card");
        card.type = "button";
        const firstThumb = pl.tracks.find((t) => t && t.thumbnail);
        const thumb = firstThumb ? createThumb(firstThumb.thumbnail, "thumb-home-card") : null;
        if (thumb) {
          card.appendChild(thumb);
        } else {
          const placeholder = el("span", "home-card-placeholder");
          placeholder.appendChild(createPlaylistIcon());
          card.appendChild(placeholder);
        }
        card.appendChild(el("span", "home-card-title", pl.name));
        card.appendChild(
          el(
            "span",
            "home-card-sub",
            pl.tracks.length + (pl.tracks.length <= 1 ? " titre" : " titres")
          )
        );
        card.addEventListener("click", () => {
          uiState.source = "history";
          uiState.historyTab = "playlists";
          uiState.activePersonalPlaylistId = pl.id;
          syncSourceNav();
          renderCatalog(controller.getSnapshot());
        });
        grid.appendChild(card);
      });
      section.appendChild(grid);
      els.catalogBody.appendChild(section);
    }

    const artistMap = new Map();
    [...favTracks, ...recentTracks].forEach((t) => {
      const name = stripTrailingTopic(String(t.artist || t.channel || "").trim());
      if (!name || name === "Artiste inconnu") return;
      const key = name.toLowerCase();
      if (!artistMap.has(key)) {
        artistMap.set(key, { name, thumbnail: t.thumbnail || null });
      }
    });
    const topArtists = Array.from(artistMap.values()).slice(0, 8);
    if (topArtists.length > 0) {
      const section = el("section", "home-section");
      section.appendChild(el("h3", "home-section-title", "Artistes écoutés"));
      const grid = el("div", "home-grid artist-shelf");
      topArtists.forEach((artist) => {
        const card = el("button", "home-card");
        card.type = "button";
        const thumb = createThumb(artist.thumbnail, "thumb-home-card");
        if (thumb) {
          card.appendChild(thumb);
        } else {
          const placeholder = el("span", "home-card-placeholder");
          placeholder.appendChild(createPlaylistIcon());
          card.appendChild(placeholder);
        }
        card.appendChild(el("span", "home-card-title", artist.name));
        card.appendChild(el("span", "home-card-sub", "Artiste"));
        card.addEventListener("click", () => openArtist(artist.name));
        grid.appendChild(card);
      });
      section.appendChild(grid);
      els.catalogBody.appendChild(section);
    }

    if (favTracks.length > 0) {
      const favSection = el("section", "home-section");
      const favHeader = el("div", "home-section-head");
      favHeader.appendChild(el("h3", "home-section-title", "Vos favoris"));
      if (favTracks.length > 6) {
        const moreFavBtn = el("button", "home-section-link", "Voir tout (" + favTracks.length + ")");
        moreFavBtn.type = "button";
        moreFavBtn.addEventListener("click", () => {
          uiState.source = "history";
          uiState.historyTab = "favorites";
          syncSourceNav();
          renderCatalog(controller.getSnapshot());
        });
        favHeader.appendChild(moreFavBtn);
      }
      favSection.appendChild(favHeader);
      const favList = el("ul", "catalog-list");
      favTracks.slice(0, 6).forEach((fav, idx) => {
        const li = el("li", "track-row");
        const mainBtn = el("button", "track-main");
        mainBtn.type = "button";
        mainBtn.appendChild(el("span", "track-index", formatIndex(idx)));
        const thumb = createThumb(fav.thumbnail, "thumb-track");
        if (thumb) mainBtn.appendChild(thumb);
        const meta = el("span", "track-meta");
        meta.appendChild(el("span", "track-title", fav.title));
        const sub = stripTrailingTopic(fav.artist || fav.channel || "");
        if (sub) meta.appendChild(el("span", "track-sub", sub));
        mainBtn.appendChild(meta);
        mainBtn.addEventListener("click", async () => {
          const entry = playback.ensureInQueue(fav, { position: "next" });
          await playback.selectEntry(fav, {
            entryId: entry ? entry.entryId : null,
            originLabel: "Favoris",
            recordHistory: true,
          });
          renderQueue();
        });
        li.appendChild(mainBtn);
        const unfavBtn = el("button", "track-queue-btn", "♥");
        unfavBtn.type = "button";
        unfavBtn.title = "Retirer des favoris";
        unfavBtn.setAttribute("aria-label", "Retirer des favoris : " + fav.title);
        unfavBtn.addEventListener("click", () => {
          libraryStore.toggleFavorite(fav);
          renderCatalog(controller.getSnapshot());
        });
        li.appendChild(unfavBtn);
        favList.appendChild(li);
      });
      favSection.appendChild(favList);
      els.catalogBody.appendChild(favSection);
    }

    const trends = uiState.trends;
    if (!trends.loaded) loadTrends();
    if (trends.error || trends.items.length > 0) {
      const title = "Tendances musique · France";
      const section = el("section", "home-section");
      section.appendChild(el("h3", "home-section-title", title));
      if (trends.error) {
        section.appendChild(createErrorCard(title, trends.error, "Réessayer", loadTrends));
      } else {
        const grid = el("div", "home-grid");
        trends.items.forEach((track) => {
          const card = el("button", "home-card");
          card.type = "button";
          card.disabled = track.availability === "unavailable";
          const thumb = createThumb(track.thumbnail, "thumb-home-card");
          if (thumb) {
            card.appendChild(thumb);
          } else {
            const placeholder = el("span", "home-card-placeholder");
            placeholder.appendChild(createPlaylistIcon());
            card.appendChild(placeholder);
          }
          card.appendChild(el("span", "home-card-title", track.title || "Titre"));
          card.appendChild(el("span", "home-card-sub", stripTrailingTopic(track.channel || "")));
          card.addEventListener("click", async () => {
            const entry = playback.ensureInQueue(track, { position: "next" });
            await playback.selectEntry(track, {
              entryId: entry ? entry.entryId : null,
              originLabel: title,
              recordHistory: true,
            });
            renderQueue();
          });
          grid.appendChild(card);
        });
        section.appendChild(grid);
      }
      els.catalogBody.appendChild(section);
    }

    finishShelves(els.catalogBody);
  }

  function loadIndependentPrefs() {
    try {
      const raw = globalThis.localStorage && globalThis.localStorage.getItem("rmusic.independent_prefs.v1");
      if (!raw) return createEmptyPreferences();
      const parsed = JSON.parse(raw);
      return {
        genres: Array.isArray(parsed.genres) ? parsed.genres.filter((s) => typeof s === "string").slice(0, 20) : [],
        artists: Array.isArray(parsed.artists) ? parsed.artists.filter((s) => typeof s === "string").slice(0, 20) : [],
        moods: Array.isArray(parsed.moods) ? parsed.moods.filter((s) => typeof s === "string").slice(0, 20) : [],
        hiddenIds: Array.isArray(parsed.hiddenIds) ? parsed.hiddenIds.filter((s) => typeof s === "string").slice(0, 200) : [],
      };
    } catch (_err) {
      return createEmptyPreferences();
    }
  }

  function renderSettingsCatalog() {
    renderSettingsView({
      els,
      independentPrefs: loadIndependentPrefs(),
      onSaveIndependentPrefs: (next) => {
        try {
          const prev = loadIndependentPrefs();
          const saved = {
            genres: Array.isArray(next.genres) ? next.genres : [],
            artists: Array.isArray(next.artists) ? next.artists : [],
            moods: Array.isArray(next.moods) ? next.moods : [],
            hiddenIds: prev.hiddenIds,
          };
          globalThis.localStorage.setItem("rmusic.independent_prefs.v1", JSON.stringify(saved));
          els.liveStatus.textContent = "Préférences indépendantes enregistrées localement.";
        } catch (_err) {
          els.liveStatus.textContent = "Impossible d’enregistrer les préférences.";
        }
      },
      onResetIndependentPrefs: () => {
        try {
          globalThis.localStorage.removeItem("rmusic.independent_prefs.v1");
          els.liveStatus.textContent = "Préférences indépendantes réinitialisées.";
        } catch (_err) {
          els.liveStatus.textContent = "Impossible de réinitialiser les préférences.";
        }
      },
    });
  }

  async function refreshLocalLibrary(query = uiState.localQuery) {
    uiState.localQuery = typeof query === "string" ? query.trim() : "";
    try {
      uiState.localTracks = await client.localLibrary(uiState.localQuery);
      renderCatalog(controller.getSnapshot());
    } catch (_err) {
      uiState.localTracks = [];
      renderCatalog(controller.getSnapshot());
    }
  }

  async function playLocalTrack(track) {
    const queueRefs = uiState.localTracks
      .filter((t) => t.availability !== "unavailable")
      .map((t) => t.trackRef);
    try {
      const pb = await client.playerLoadLocal(track.trackRef, queueRefs, 0, true);
      uiState.lyricsTrackRef = null;
      applyPlaybackState(pb);
      els.liveStatus.textContent = "Lecture de « " + track.title + " ».";
      renderCatalog(controller.getSnapshot());
    } catch (_err) {
      els.liveStatus.textContent = "Impossible de lire ce fichier audio.";
    }
  }

  async function handleImport(kind) {
    els.liveStatus.textContent =
      kind === "folder" ? "Sélection d’un dossier audio…" : "Sélection de fichiers audio…";
    try {
      const res = kind === "folder"
        ? await client.localImportFolder()
        : await client.localImportFiles();
      uiState.source = "local";
      uiState.localTracks = res.tracks;
      syncSourceNav();
      if (res.summary.added > 0 || res.summary.updated > 0) {
        els.liveStatus.textContent =
          res.summary.added + " ajouté(s), " + res.summary.updated + " mis à jour (" + res.summary.total + " au total).";
      } else {
        els.liveStatus.textContent = "Import annulé ou aucun nouveau fichier audio trouvé.";
      }
      renderCatalog(controller.getSnapshot());
    } catch (_err) {
      els.liveStatus.textContent = "Import audio indisponible dans cet environnement.";
    }
  }

  function renderLocalCatalog() {
    clearChildren(els.catalogBody);
    els.catalogHeading.textContent = uiState.localQuery
      ? "Musique locale · « " + uiState.localQuery + " »"
      : "Bibliothèque locale";
    els.catalogCount.textContent = String(uiState.localTracks.length);
    if (uiState.localTracks.length === 0) {
      els.catalogBody.appendChild(
        createStateCard(
          uiState.localQuery ? "Aucun titre local trouvé" : "Votre bibliothèque locale est vide",
          uiState.localQuery
            ? "Essayez un autre titre, artiste ou album."
            : "Importez des fichiers MP3, FLAC, M4A, AAC, WAV, OGG ou Opus pour écouter avec paroles LRC.",
          uiState.localQuery ? null : "Importer un dossier",
          uiState.localQuery ? null : () => handleImport("folder")
        )
      );
      return;
    }

    const list = el("ul", "catalog-list");
    uiState.localTracks.forEach((track, index) => {
      const li = el("li", "track-row");
      const isUnavailable = track.availability === "unavailable";
      const isActive = Boolean(uiState.localTrack && uiState.localTrack.trackRef === track.trackRef);
      li.setAttribute("data-active", isActive ? "true" : "false");
      li.setAttribute("data-unavailable", isUnavailable ? "true" : "false");

      const mainBtn = el("button", "track-main");
      mainBtn.type = "button";
      mainBtn.disabled = isUnavailable;
      mainBtn.setAttribute("data-track-ref", track.trackRef);
      mainBtn.appendChild(el("span", "track-index", formatIndex(index)));
      const thumbNode = createThumb(track.thumbnail, "thumb-track");
      if (thumbNode) {
        mainBtn.appendChild(thumbNode);
      }

      const meta = el("span", "track-meta");
      meta.appendChild(el("span", "track-title", track.title));
      const parts = [track.artist || "Artiste inconnu"];
      if (track.album) {
        parts.push(track.album);
      }
      if (track.hasLyrics) {
        parts.push("LRC");
      }
      if (isUnavailable) {
        parts.push("Fichier absent");
      }
      meta.appendChild(el("span", "track-sub", parts.join(" · ")));
      mainBtn.appendChild(meta);

      if (track.duration && track.duration !== "--:--") {
        mainBtn.appendChild(el("span", "track-duration", track.duration));
      }
      mainBtn.addEventListener("click", () => playLocalTrack(track));
      li.appendChild(mainBtn);

      const queueBtn = el("button", "track-queue-btn", "+");
      queueBtn.type = "button";
      queueBtn.setAttribute("aria-label", "Ajouter à la file : " + track.title);
      queueBtn.addEventListener("click", () => addToQueue(track));
      li.appendChild(queueBtn);

      const removeBtn = el("button", "track-remove-btn", "×");
      removeBtn.type = "button";
      removeBtn.setAttribute("aria-label", "Retirer de la bibliothèque (sans supprimer le fichier) : " + track.title);
      removeBtn.addEventListener("click", async () => {
        try {
          await client.localRemoveTrack(track.trackRef);
          await refreshLocalLibrary();
          els.liveStatus.textContent = "Titre retiré de la bibliothèque (fichier conservé).";
        } catch (_err) {
          els.liveStatus.textContent = "Impossible de retirer ce titre.";
        }
      });
      li.appendChild(removeBtn);

      list.appendChild(li);
    });
    els.catalogBody.appendChild(list);
  }

  let activeContextMenu = null;
  let draggedQueueEntryId = null;

  function closeContextMenu({ restoreFocus = false } = {}) {
    if (!activeContextMenu) {
      return;
    }
    const { backdrop, trigger } = activeContextMenu;
    activeContextMenu = null;
    if (backdrop && backdrop.parentNode) {
      backdrop.parentNode.removeChild(backdrop);
    }
    if (restoreFocus && trigger && typeof trigger.focus === "function") {
      trigger.focus();
    }
  }

  function openTrackContextMenu(track, trigger, options = {}) {
    if (!track || typeof track !== "object") {
      return;
    }
    closeContextMenu();
    const isUnavailable = track.availability === "unavailable";
    const artistLabel = (track.artist || track.channel || "").trim();
    const isFav = libraryStore.isFavorite(track);

    const backdrop = el("div", "rm-menu-backdrop");
    backdrop.addEventListener("click", (event) => {
      if (event.target === backdrop) {
        closeContextMenu({ restoreFocus: true });
      }
    });

    const menu = el("div", "rm-menu");
    menu.setAttribute("role", "menu");
    menu.setAttribute("aria-label", "Actions pour " + (track.title || "ce titre"));

    const header = el("div", "rm-menu-header");
    header.appendChild(el("p", "rm-menu-title", track.title || "Titre"));
    if (artistLabel) {
      header.appendChild(el("p", "rm-menu-sub", artistLabel));
    }
    menu.appendChild(header);

    const items = [];
    function addMenuItem(label, action, disabled = false) {
      const btn = el("button", "rm-menu-item", label);
      btn.type = "button";
      btn.setAttribute("role", "menuitem");
      btn.disabled = disabled;
      btn.addEventListener("click", () => {
        closeContextMenu({ restoreFocus: false });
        action();
      });
      menu.appendChild(btn);
      if (!disabled) {
        items.push(btn);
      }
    }

    addMenuItem(
      "Lire maintenant",
      async () => {
        const entry = options.entryId
          ? { entryId: options.entryId }
          : playback.ensureInQueue(track, { position: "next" });
        await playback.selectEntry(track, {
          entryId: entry ? entry.entryId : null,
          originLabel: options.originLabel || "Menu",
          recordHistory: true,
        });
        renderQueue();
      },
      isUnavailable
    );

    if (!options.entryId) {
      addMenuItem(
        "Lire ensuite",
        () => {
          playback.playNext(track);
          els.liveStatus.textContent =
            "Placé ensuite dans la file : " + (track.title || "Titre") + ".";
          renderQueue();
        },
        isUnavailable
      );
      addMenuItem(
        "Ajouter à la fin de la file",
        () => {
          playback.addToEnd(track);
          els.liveStatus.textContent =
            "Ajouté à la file : " + (track.title || "Titre") + ".";
          renderQueue();
        },
        isUnavailable
      );
    }

    addMenuItem(
      isFav ? "Retirer des favoris" : "Ajouter aux favoris",
      () => {
        const added = libraryStore.toggleFavorite(track);
        els.liveStatus.textContent = added
          ? "Ajouté aux favoris : " + (track.title || "Titre") + "."
          : "Retiré des favoris : " + (track.title || "Titre") + ".";
        renderAll(controller.getSnapshot());
      }
    );

    personalPlaylists.list().forEach((pl) => {
      addMenuItem("Ajouter à « " + pl.name + " »", () => {
        const res = personalPlaylists.addTrack(pl.id, track);
        if (res.ok) {
          els.liveStatus.textContent =
            "Ajouté à « " + pl.name + " » : " + (track.title || "Titre") + ".";
        } else if (res.duplicate) {
          els.liveStatus.textContent = "Déjà présent dans « " + pl.name + " ».";
        }
      });
    });

    if (artistLabel) {
      addMenuItem("Voir la fiche artiste", () => openArtist(artistLabel));
    }

    addMenuItem("Fermer", () => {
      closeContextMenu({ restoreFocus: true });
    });

    menu.addEventListener("keydown", (event) => {
      if (event.key === "Escape") {
        event.preventDefault();
        closeContextMenu({ restoreFocus: true });
        return;
      }
      if (items.length === 0) return;
      const curIdx = items.indexOf(document.activeElement);
      if (event.key === "ArrowDown") {
        event.preventDefault();
        items[(curIdx + 1) % items.length].focus();
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        items[(curIdx - 1 + items.length) % items.length].focus();
      } else if (event.key === "Home") {
        event.preventDefault();
        items[0].focus();
      } else if (event.key === "End") {
        event.preventDefault();
        items[items.length - 1].focus();
      }
    });

    backdrop.appendChild(menu);
    document.body.appendChild(backdrop);
    activeContextMenu = { backdrop, trigger };
    if (items.length > 0) {
      items[0].focus();
    }
  }

  function bindTrackContextMenu(rowEl, track, options = {}) {
    rowEl.addEventListener("contextmenu", (event) => {
      event.preventDefault();
      openTrackContextMenu(track, rowEl.querySelector("button") || rowEl, options);
    });
    rowEl.addEventListener("keydown", (event) => {
      if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
        event.preventDefault();
        openTrackContextMenu(track, event.target || rowEl, options);
      }
    });
  }

  function createAddToPlaylistControl(track) {
    const lists = personalPlaylists.list();
    if (lists.length === 0) {
      return null;
    }
    const sel = document.createElement("select");
    sel.className = "track-playlist-select";
    sel.setAttribute("aria-label", "Ajouter à une playlist RMusic : " + (track.title || "Titre"));
    const placeholder = document.createElement("option");
    placeholder.value = "";
    placeholder.textContent = "+ Playlist";
    sel.appendChild(placeholder);
    lists.forEach((pl) => {
      const opt = document.createElement("option");
      opt.value = pl.id;
      opt.textContent = pl.name;
      sel.appendChild(opt);
    });
    sel.addEventListener("change", () => {
      const pid = sel.value;
      sel.value = "";
      if (!pid) return;
      const res = personalPlaylists.addTrack(pid, track);
      if (res.ok) {
        els.liveStatus.textContent =
          "Ajouté à « " + res.playlist.name + " » : " + (track.title || "Titre") + ".";
      } else if (res.duplicate && res.playlist) {
        els.liveStatus.textContent =
          "Déjà présent dans « " + res.playlist.name + " ».";
      } else {
        els.liveStatus.textContent = "Impossible d’ajouter ce titre à la playlist.";
      }
    });
    return sel;
  }

  function renderHistoryCatalog() {
    renderLibraryView({
      els,
      state: uiState,
      libraryStore,
      personalPlaylists,
      onSyncNav: syncSourceNav,
      onNotice: (msg) => {
        els.liveStatus.textContent = msg;
      },
      onPlayTrack: async (entry, originLabel) => {
        const qEntry = playback.ensureInQueue(entry, { position: "next" });
        await playback.selectEntry(entry, {
          entryId: qEntry ? qEntry.entryId : null,
          originLabel,
          recordHistory: true,
        });
        renderQueue();
      },
      onPlayAll: async (tracks, originLabel, shuffle) => {
        const playable = (tracks || []).filter((t) => t && t.availability !== "unavailable");
        if (playable.length === 0) return;
        const ordered = shuffle
          ? [...playable].sort(() => Math.random() - 0.5)
          : playable;
        let firstEntry = null;
        ordered.forEach((t, i) => {
          const added = playback.addToEnd(t);
          if (i === 0) firstEntry = added;
        });
        if (firstEntry) {
          await playback.selectEntry(firstEntry.track, {
            entryId: firstEntry.entryId,
            originLabel,
            recordHistory: true,
          });
        }
        renderQueue();
      },
      onPlayNext: (entry) => {
        playback.playNext(entry);
        els.liveStatus.textContent = "Placé ensuite dans la file : " + (entry.title || "Titre") + ".";
      },
      onOpenArtist: openArtist,
      onRenderQueue: renderQueue,
      createAddToPlaylistControl,
      bindTrackContextMenu,
      rerender: renderHistoryCatalog,
    });
  }

  async function openArtist(rawName, { skipHistory = false } = {}) {
    const name = typeof rawName === "string" ? rawName.trim() : "";
    if (name.length < 2) {
      return;
    }
    uiState.source = "artist";
    uiState.artistQuery = name;
    uiState.artistLoading = true;
    uiState.artistData = null;
    uiState.artistError = "";
    if (!skipHistory) {
      snapshotNavState();
    }
    syncSourceNav();
    renderArtistCatalog();
    try {
      const meta = await client.artistMetadata(name);
      if (uiState.artistQuery !== name) {
        return;
      }
      uiState.artistLoading = false;
      uiState.artistData = meta;
      if (!meta) {
        uiState.artistError = "Aucune fiche vérifiée trouvée pour cet artiste.";
      }
    } catch (_err) {
      if (uiState.artistQuery !== name) {
        return;
      }
      uiState.artistLoading = false;
      uiState.artistError = "Impossible de récupérer la fiche artiste pour le moment.";
    }
    if (uiState.source === "artist") {
      renderArtistCatalog();
    }
  }

  function renderArtistCatalog() {
    renderArtistView({
      els,
      artistQuery: uiState.artistQuery,
      artistLoading: uiState.artistLoading,
      artistData: uiState.artistData,
      artistError: uiState.artistError,
      libraryData: {
        favorites: libraryStore.getFavorites(),
        recent: libraryStore.getRecent(),
        personalPlaylists: personalPlaylists.list(),
      },
      onSearchArtist: (name) => {
        els.searchInput.value = name;
        uiState.source = "youtube";
        snapshotNavState();
        syncSourceNav();
        controller.search(name, null);
      },
      onOpenAlbum: (album) => openAlbum(album),
      onPlayTrack: async (entry, originLabel) => {
        const qEntry = playback.ensureInQueue(entry, { position: "next" });
        await playback.selectEntry(entry, {
          entryId: qEntry ? qEntry.entryId : null,
          originLabel,
          recordHistory: true,
        });
        renderQueue();
      },
      onPlayNext: (entry) => {
        playback.playNext(entry);
        els.liveStatus.textContent = "Placé ensuite dans la file : " + (entry.title || "Titre") + ".";
        renderQueue();
      },
      onToggleFavorite: (entry) => {
        libraryStore.toggleFavorite(entry);
        renderArtistCatalog();
      },
      isFavorite: (entry) => libraryStore.isFavorite(entry),
      bindContextMenu: bindTrackContextMenu,
    });
  }

  function openAlbum(album) {
    if (!album || typeof album !== "object") return;
    uiState.activeAlbum = album;
    uiState.source = "album";
    snapshotNavState();
    syncSourceNav();
    renderCatalog(controller.getSnapshot());
  }

  function renderAlbumCatalog() {
    renderAlbumView({
      els,
      album: uiState.activeAlbum,
      onBack: () => {
        if (uiState.artistQuery) {
          uiState.source = "artist";
        } else {
          uiState.source = "home";
        }
        syncSourceNav();
        renderCatalog(controller.getSnapshot());
      },
      onOpenArtist: (name) => openArtist(name),
      onPlayTrack: async (entry, originLabel) => {
        const qEntry = playback.ensureInQueue(entry, { position: "next" });
        await playback.selectEntry(entry, {
          entryId: qEntry ? qEntry.entryId : null,
          originLabel,
          recordHistory: true,
        });
        renderQueue();
      },
      onPlayAll: async (tracks, originLabel) => {
        if (!Array.isArray(tracks) || tracks.length === 0) return;
        const firstEntry = playback.ensureInQueue(tracks[0], { position: "next" });
        for (let i = 1; i < tracks.length; i++) {
          playback.ensureInQueue(tracks[i], { position: "end" });
        }
        await playback.selectEntry(tracks[0], {
          entryId: firstEntry ? firstEntry.entryId : null,
          originLabel,
          recordHistory: true,
        });
        renderQueue();
      },
      onPlayNext: (entry) => {
        playback.playNext(entry);
        els.liveStatus.textContent = "Placé ensuite dans la file : " + (entry.title || "Titre") + ".";
        renderQueue();
      },
    });
  }

  function renderCatalog(snapshot) {
    syncSourceNav();
    if (uiState.source === "album") {
      renderAlbumCatalog();
      return;
    }
    if (uiState.source === "artist") {
      renderArtistCatalog();
      return;
    }
    if (uiState.source === "home") {
      renderHomeCatalog(snapshot);
      return;
    }
    if (uiState.source === "settings") {
      renderSettingsCatalog();
      return;
    }
    if (uiState.source === "local") {
      renderLocalCatalog();
      return;
    }
    if (uiState.source === "history") {
      renderHistoryCatalog();
      return;
    }
    const savedFocus = captureContainerFocus(els.catalogBody);
    clearChildren(els.catalogBody);
    const items = snapshot.searchResults;
    const nextCursor = snapshot.searchNext;
    const { errorMessage, busy: isBusy } = snapshot;

    if (els.catalogPanel) {
      els.catalogPanel.setAttribute("aria-busy", isBusy ? "true" : "false");
    }
    els.catalogHeading.textContent = "Résultats";

    if (errorMessage) {
      els.catalogCount.textContent = "0";
      const canRetry = Boolean(snapshot.lastQuery);
      els.catalogBody.appendChild(
        createErrorCard(
          "Action impossible",
          errorMessage,
          canRetry ? "Réessayer" : null,
          canRetry ? () => controller.search(snapshot.lastQuery) : null
        )
      );
      restoreCatalogFocus(savedFocus);
      return;
    }

    if (isBusy && items.length === 0) {
      els.catalogCount.textContent = "…";
      els.catalogBody.appendChild(
        createStateCard(
          "Recherche en cours…",
          "Récupération des titres.",
          null,
          null
        )
      );
      restoreCatalogFocus(savedFocus);
      return;
    }

    if (items.length === 0) {
      els.catalogCount.textContent = "0";
      els.catalogBody.appendChild(
        createStateCard(
          snapshot.lastQuery ? "Aucun résultat" : "Trouvez votre prochain morceau",
          snapshot.lastQuery
            ? "Essayez un autre titre ou un nom d’artiste."
            : "Saisissez un titre ou un nom d’artiste dans la recherche.",
          null,
          null
        )
      );
      restoreCatalogFocus(savedFocus);
      return;
    }

    els.catalogCount.textContent = String(items.length);

    const list = el("ul", "catalog-list");

    items.forEach((track, index) => {
      const li = el("li", "track-row");
      const isUnavailable = track.availability === "unavailable";
      const currentTrack = uiState.localTrack || snapshot.selectedTrack;
      const isActive =
        Boolean(currentTrack && currentTrack.trackRef === track.trackRef);
      li.setAttribute("data-active", isActive ? "true" : "false");
      li.setAttribute("data-unavailable", isUnavailable ? "true" : "false");

      const mainBtn = el("button", "track-main");
      mainBtn.type = "button";
      mainBtn.disabled = isUnavailable;
      mainBtn.setAttribute("data-track-ref", track.trackRef);
      mainBtn.setAttribute("data-track-index", String(index));
      if (isActive) {
        mainBtn.setAttribute("aria-current", "true");
      }
      mainBtn.appendChild(el("span", "track-index", formatIndex(index)));
      const thumbNode = createThumb(track.thumbnail, "thumb-track");
      if (thumbNode) {
        mainBtn.appendChild(thumbNode);
      }

      const meta = el("span", "track-meta");
      const parsedCredits = parseArtistCredits(track.channel || "", track.title || "");
      const primaryArtist = parsedCredits.credits.length > 0
        ? parsedCredits.credits[0].name
        : stripTrailingTopic(typeof track.channel === "string" ? track.channel.trim() : "");
      const creditNames = parsedCredits.credits.map((c) => c.name).join(", ");
      meta.appendChild(el("span", "track-title", track.title));
      const channelText = primaryArtist;
      const subDisplay = creditNames || channelText;
      const subText = isUnavailable
        ? subDisplay
          ? subDisplay + " · Indisponible"
          : "Indisponible"
        : subDisplay;
      if (subText) {
        meta.appendChild(el("span", "track-sub", subText));
      }
      mainBtn.appendChild(meta);

      const durationText = typeof track.duration === "string" ? track.duration.trim() : "";
      if (durationText) {
        mainBtn.appendChild(el("span", "track-duration", durationText));
      }

      mainBtn.addEventListener("click", async () => {
        const originLabel = snapshot.lastQuery
          ? "Recherche · " + snapshot.lastQuery
          : "Recherche";
        const prevTrack = uiState.localTrack;
        const prevOrigin = uiState.localOriginLabel;
        const entry = playback.ensureInQueue(track, { position: "next" });
        uiState.localTrack = { ...track };
        uiState.localOriginLabel = originLabel;
        uiState.lyricsTrackRef = null;
        uiState.lyrics = null;
        renderAll(controller.getSnapshot());
        const res = await playback.selectEntry(track, {
          entryId: entry ? entry.entryId : null,
          originLabel,
          recordHistory: true,
        });
        if (res && res.ok) {
          ensurePolling();
          client.playerState().then(applyPlaybackState).catch(() => {});
          renderQueue();
        } else if (!res || !res.dropped) {
          uiState.localTrack = prevTrack;
          uiState.localOriginLabel = prevOrigin;
          renderAll(controller.getSnapshot());
        }
      });
      li.appendChild(mainBtn);

      const artistBtn = el("button", "track-queue-btn", "i");
      artistBtn.type = "button";
      artistBtn.disabled = !channelText;
      artistBtn.title = channelText ? "Fiche artiste : " + channelText : "Artiste inconnu";
      artistBtn.setAttribute("aria-label", channelText ? "Voir la fiche artiste : " + channelText : "Artiste inconnu");
      artistBtn.addEventListener("click", () => openArtist(channelText));
      li.appendChild(artistBtn);

      if (parsedCredits.credits.length > 1) {
        parsedCredits.credits.slice(1).forEach((featCredit) => {
          const featBtn = el("button", "track-queue-btn", featCredit.name);
          featBtn.type = "button";
          featBtn.title = "Fiche artiste : " + featCredit.name;
          featBtn.setAttribute("aria-label", "Voir la fiche artiste : " + featCredit.name);
          featBtn.addEventListener("click", () => openArtist(featCredit.name));
          li.appendChild(featBtn);
        });
      }

      const isFav = libraryStore.isFavorite(track);
      const favBtn = el("button", "track-queue-btn", isFav ? "♥" : "♡");
      favBtn.type = "button";
      favBtn.title = isFav ? "Retirer des favoris" : "Ajouter aux favoris";
      favBtn.setAttribute("aria-pressed", isFav ? "true" : "false");
      favBtn.setAttribute(
        "aria-label",
        (isFav ? "Retirer des favoris : " : "Ajouter aux favoris : ") + track.title
      );
      favBtn.addEventListener("click", () => {
        const added = libraryStore.toggleFavorite(track);
        els.liveStatus.textContent = added
          ? "Ajouté aux favoris : " + track.title + "."
          : "Retiré des favoris : " + track.title + ".";
        renderCatalog(controller.getSnapshot());
      });
      li.appendChild(favBtn);

      const addPlSel = createAddToPlaylistControl(track);
      if (addPlSel) {
        li.appendChild(addPlSel);
      }
      bindTrackContextMenu(li, track, {
        originLabel: "Recherche",
      });

      const playNextBtn = el("button", "track-queue-btn", "↳");
      playNextBtn.type = "button";
      playNextBtn.disabled = isUnavailable;
      playNextBtn.title = "Lire ensuite";
      playNextBtn.setAttribute("aria-label", "Lire ensuite : " + track.title);
      playNextBtn.addEventListener("click", () => {
        playback.playNext(track);
        els.liveStatus.textContent = "Lire ensuite : " + track.title + ".";
        renderQueue();
      });
      li.appendChild(playNextBtn);

      const queueBtn = el("button", "track-queue-btn", "+");
      queueBtn.type = "button";
      queueBtn.title = "Ajouter à la fin de la file";
      queueBtn.setAttribute("data-queue-track-index", String(index));
      queueBtn.setAttribute("aria-label", "Ajouter à la file : " + track.title);
      queueBtn.addEventListener("click", () => addToQueue(track));
      li.appendChild(queueBtn);

      list.appendChild(li);
    });

    els.catalogBody.appendChild(list);

    if (nextCursor) {
      const moreBtn = el("button", "btn-text-action pagination-btn", "Charger la suite");
      moreBtn.type = "button";
      moreBtn.disabled = isBusy;
      moreBtn.addEventListener("click", () => controller.search(snapshot.lastQuery, nextCursor));
      els.catalogBody.appendChild(moreBtn);
    }
    restoreCatalogFocus(savedFocus);
  }

  function moveQueueItem(entryId, delta) {
    const ok = delta < 0 ? queue.moveUp(entryId) : queue.moveDown(entryId);
    if (!ok) {
      return;
    }
    uiState.pendingFocusKey = entryId + ":" + (delta < 0 ? "up" : "down");
    renderQueue();
  }

  function removeQueueItem(entryId) {
    const entries = queue.snapshot().entries;
    const idx = entries.findIndex((entry) => entry.entryId === entryId);
    const fallback = entries[idx + 1] || entries[idx - 1] || null;
    queue.remove(entryId);
    uiState.pendingFocusKey = fallback ? fallback.entryId + ":remove" : "queue:empty";
    renderQueue();
  }

  async function handleManualNext() {
    if (playback) {
      await playback.advanceNext({ fromAutoEnd: false });
      renderQueue();
      return;
    }
    const candidate = playlists.peekNextCandidate();
    if (!candidate) {
      els.liveStatus.textContent = "Aucun titre lisible suivant dans la file.";
      return;
    }
    const res = await controller.selectTrack(candidate.track);
    if (res && res.ok) {
      uiState.localTrack = { ...candidate.track };
      uiState.localOriginLabel = "Depuis la file";
      playlists.markEntryCurrent(candidate.entryId);
      ensurePolling();
      client.playerState().then(applyPlaybackState).catch(() => {});
    } else {
      els.liveStatus.textContent = "Impossible de lancer le titre suivant.";
    }
    renderQueue();
  }

  function renderQueue() {
    const nextActionHadFocus = document.activeElement === els.queueNextAction;
    const bodyHadFocus = Boolean(
      els.queueBody && document.activeElement && els.queueBody.contains(document.activeElement)
    );
    clearChildren(els.queueBody);
    const qSnap = queue.snapshot();
    const plSnap = playlists.getSnapshot();
    els.queueCount.textContent = String(qSnap.entries.length);

    syncTransportNextButton();
    syncTransportPrevButton();

    if (qSnap.entries.length === 0) {
      els.queueBody.appendChild(
        createStateCard(
          "La file est vide",
          "Ajoutez des titres depuis une recherche ou une playlist.",
          null,
          null
        )
      );
      const shouldFocusEmptyQueue =
        uiState.pendingFocusKey === "queue:empty" || nextActionHadFocus || bodyHadFocus;
      uiState.pendingFocusKey = null;
      if (shouldFocusEmptyQueue) {
        if (uiState.queueCollapsed && els.queueToggle) {
          els.queueToggle.focus();
        } else if (els.queuePanel) {
          els.queuePanel.focus();
        }
      }
      return;
    }

    const list = el("ol", "queue-list");
    const nextCandidate = playback
      ? playback.findNextCandidate({ fromAutoEnd: false })
      : playlists.peekNextCandidate();
    let focusTarget = null;

    qSnap.entries.forEach((entry, index) => {
      const track = entry.track;
      const isUnavailable = track.availability === "unavailable";
      const isCurrent = plSnap.currentEntryId === entry.entryId;
      const isNext = Boolean(nextCandidate && nextCandidate.entryId === entry.entryId);
      if (isNext) {
        const upNextLi = el("li", "queue-up-next-heading", "À suivre");
        upNextLi.setAttribute("aria-hidden", "true");
        list.appendChild(upNextLi);
      }
      const li = el("li", "queue-row");
      li.setAttribute("data-unavailable", isUnavailable ? "true" : "false");
      li.setAttribute("data-current", isCurrent ? "true" : "false");
      li.setAttribute("data-next", isNext ? "true" : "false");
      li.setAttribute("data-entry-id", entry.entryId);
      li.draggable = true;
      li.addEventListener("dragstart", (event) => {
        draggedQueueEntryId = entry.entryId;
        li.classList.add("is-dragging");
        if (event.dataTransfer) {
          event.dataTransfer.effectAllowed = "move";
          event.dataTransfer.setData("text/plain", entry.entryId);
        }
      });
      li.addEventListener("dragover", (event) => {
        if (!draggedQueueEntryId || draggedQueueEntryId === entry.entryId) {
          return;
        }
        event.preventDefault();
        if (event.dataTransfer) {
          event.dataTransfer.dropEffect = "move";
        }
        li.classList.add("is-drag-over");
      });
      li.addEventListener("dragleave", () => {
        li.classList.remove("is-drag-over");
      });
      li.addEventListener("drop", (event) => {
        event.preventDefault();
        li.classList.remove("is-drag-over");
        const sourceId =
          draggedQueueEntryId ||
          (event.dataTransfer ? event.dataTransfer.getData("text/plain") : "");
        draggedQueueEntryId = null;
        if (!sourceId || sourceId === entry.entryId) {
          return;
        }
        if (queue.move(sourceId, index)) {
          els.liveStatus.textContent =
            "Ordre de la file mis à jour (position " + (index + 1) + ").";
          persistSession(true);
          renderQueue();
        }
      });
      li.addEventListener("dragend", () => {
        draggedQueueEntryId = null;
        li.classList.remove("is-dragging");
        li.classList.remove("is-drag-over");
      });
      bindTrackContextMenu(li, track, { entryId: entry.entryId, originLabel: "Depuis la file" });

      li.appendChild(el("span", "queue-index", formatIndex(index)));
      const qThumb = createThumb(track.thumbnail, "thumb-queue");
      if (qThumb) {
        li.appendChild(qThumb);
      }

      const meta = el("div", "queue-meta");
      meta.appendChild(el("p", "track-title", track.title));
      const channelText = typeof track.channel === "string" ? track.channel.trim() : "";
      const subText = isUnavailable
        ? channelText
          ? channelText + " · Indisponible"
          : "Indisponible"
        : channelText;
      if (subText) {
        meta.appendChild(el("p", "track-sub", subText));
      }
      li.appendChild(meta);

      const controls = el("div", "queue-controls");

      const playBtn = el("button", "btn-queue-icon", "▶");
      playBtn.type = "button";
      playBtn.disabled = isUnavailable;
      playBtn.title = "Lire ce titre";
      playBtn.setAttribute("aria-label", "Lire dans la file : " + track.title);
      playBtn.addEventListener("click", async () => {
        const res = await playback.selectEntry(track, {
          entryId: entry.entryId,
          originLabel: "Depuis la file",
          recordHistory: true,
        });
        if (res && res.ok) {
          ensurePolling();
          client.playerState().then(applyPlaybackState).catch(() => {});
        } else if (!res || !res.dropped) {
          els.liveStatus.textContent = "Impossible de lancer ce titre.";
        }
        renderQueue();
      });
      controls.appendChild(playBtn);

      const upBtn = el("button", "btn-queue-icon", "↑");
      upBtn.type = "button";
      upBtn.disabled = index === 0;
      upBtn.setAttribute("aria-label", "Monter dans la file : " + track.title);
      upBtn.addEventListener("click", () => moveQueueItem(entry.entryId, -1));
      controls.appendChild(upBtn);

      const downBtn = el("button", "btn-queue-icon", "↓");
      downBtn.type = "button";
      downBtn.disabled = index === qSnap.entries.length - 1;
      downBtn.setAttribute("aria-label", "Descendre dans la file : " + track.title);
      downBtn.addEventListener("click", () => moveQueueItem(entry.entryId, 1));
      controls.appendChild(downBtn);

      const removeBtn = el("button", "btn-queue-icon", "×");
      removeBtn.type = "button";
      removeBtn.setAttribute("aria-label", "Retirer de la file : " + track.title);
      removeBtn.addEventListener("click", () => removeQueueItem(entry.entryId));
      controls.appendChild(removeBtn);

      if (uiState.pendingFocusKey === entry.entryId + ":up") {
        focusTarget = !upBtn.disabled ? upBtn : !downBtn.disabled ? downBtn : removeBtn;
      } else if (uiState.pendingFocusKey === entry.entryId + ":down") {
        focusTarget = !downBtn.disabled ? downBtn : !upBtn.disabled ? upBtn : removeBtn;
      } else if (!focusTarget && uiState.pendingFocusKey === entry.entryId + ":remove") {
        focusTarget = removeBtn;
      } else if (
        !focusTarget &&
        nextActionHadFocus &&
        els.queueNextAction &&
        (els.queueNextAction.disabled || els.queueNextAction.hidden) &&
        isCurrent
      ) {
        focusTarget = !upBtn.disabled ? upBtn : !downBtn.disabled ? downBtn : removeBtn;
      }

      li.appendChild(controls);
      list.appendChild(li);
    });

    els.queueBody.appendChild(list);
    uiState.pendingFocusKey = null;
    if (!focusTarget && nextActionHadFocus && els.queueNextAction && (els.queueNextAction.disabled || els.queueNextAction.hidden)) {
      focusTarget = els.queueBody.querySelector("button:not(:disabled)") || els.queuePanel;
    } else if (!focusTarget && bodyHadFocus) {
      focusTarget = els.queueBody.querySelector("button:not(:disabled)") || els.queuePanel;
    }
    if (focusTarget) {
      focusTarget.focus();
    }
    syncQueueLayout();
  }

  function renderAll(snapshot) {
    els.liveStatus.textContent = snapshot.notice;
    els.searchSubmit.disabled = snapshot.busy;
    renderPlayerSlot(snapshot);
    renderCatalog(snapshot);
    renderQueue();
  }

  function toggleQueue() {
    uiState.queueCollapsed = !uiState.queueCollapsed;
    syncQueueLayout();
  }

  els.searchForm.addEventListener("submit", (event) => {
    event.preventDefault();
    if (uiState.source === "local") {
      refreshLocalLibrary(els.searchInput.value);
      return;
    }
    uiState.source = "youtube";
    snapshotNavState();
    syncSourceNav();
    controller.search(els.searchInput.value, null);
  });

  if (els.sourceHomeBtn) {
    els.sourceHomeBtn.addEventListener("click", () => {
      uiState.source = "home";
      snapshotNavState();
      syncSourceNav();
      renderCatalog(controller.getSnapshot());
    });
  }
  if (els.sourceLocalBtn) {
    els.sourceLocalBtn.addEventListener("click", () => {
      uiState.source = "local";
      snapshotNavState();
      syncSourceNav();
      refreshLocalLibrary(els.searchInput.value);
    });
  }
  if (els.sourceHistoryBtn) {
    els.sourceHistoryBtn.addEventListener("click", () => openCollection("recent"));
  }
  if (els.sourceYtBtn) {
    els.sourceYtBtn.addEventListener("click", () => {
      uiState.source = "youtube";
      snapshotNavState();
      syncSourceNav();
      renderCatalog(controller.getSnapshot());
      els.searchInput.focus();
    });
  }
  if (els.sourceSettingsBtn) {
    els.sourceSettingsBtn.addEventListener("click", async () => {
      uiState.source = "settings";
      snapshotNavState();
      syncSourceNav();
      try {
        const s = await client.ytmGetSettings();
        if (s && s.audioQuality) {
          uiState.audioQuality = s.audioQuality;
        }
      } catch (_err) {
        // Garde la valeur courante
      }
      renderCatalog(controller.getSnapshot());
    });
  }
  if (els.importFilesBtn) {
    els.importFilesBtn.addEventListener("click", () => handleImport("files"));
  }
  if (els.importFolderBtn) {
    els.importFolderBtn.addEventListener("click", () => handleImport("folder"));
  }
  if (els.openOfficialBtn) {
    els.openOfficialBtn.addEventListener("click", async () => {
      if (!uiState.failedTrackRef) return;
      try {
        await client.openOfficialLink(uiState.failedTrackRef);
        els.liveStatus.textContent = "Titre ouvert sur YouTube dans le navigateur système.";
      } catch (err) {
        els.liveStatus.textContent = errorMessageFor(err);
      }
    });
  }

  if (els.transportPlay) {
    els.transportPlay.addEventListener("click", async () => {
      try {
        const pb = await client.playerControl("toggle");
        applyPlaybackState(pb);
      } catch (_err) {
        // Ignore
      }
    });
  }
  if (els.transportPrev) {
    els.transportPrev.addEventListener("click", async () => {
      const caps = (uiState.playback && uiState.playback.capabilities) || {};
      await playback.goPrevious({ capabilitiesPrevious: Boolean(caps.previous) });
    });
  }
  if (els.transportShuffle) {
    els.transportShuffle.addEventListener("click", () => {
      const shuf = playback.toggleShuffle();
      els.transportShuffle.setAttribute("aria-pressed", shuf ? "true" : "false");
      els.transportShuffle.setAttribute(
        "aria-label",
        shuf ? "Désactiver la lecture aléatoire de la file" : "Activer la lecture aléatoire de la file"
      );
      els.liveStatus.textContent = shuf ? "Lecture aléatoire activée." : "Lecture aléatoire désactivée.";
      renderQueue();
    });
  }
  if (els.transportRepeat) {
    els.transportRepeat.addEventListener("click", () => {
      const rep = playback.cycleRepeat();
      els.transportRepeat.setAttribute("data-repeat", rep);
      const label =
        rep === "one"
          ? "Répétition du titre activée."
          : rep === "all"
            ? "Répétition de la file activée."
            : "Répétition désactivée.";
      els.transportRepeat.setAttribute("aria-label", label);
      els.liveStatus.textContent = label;
      renderQueue();
    });
  }
  if (els.transportMute) {
    els.transportMute.addEventListener("click", async () => {
      try {
        const pb = await client.playerControl("mute");
        applyPlaybackState(pb);
      } catch (_err) {
        // Ignore
      }
    });
  }
  if (els.transportVolume) {
    els.transportVolume.addEventListener("input", async () => {
      const value = Number(els.transportVolume.value) / 100;
      try {
        const pb = await client.playerControl("volume", value);
        applyPlaybackState(pb);
      } catch (_err) {
        // Ignore
      }
    });
  }
  if (els.transportSeek) {
    els.transportSeek.addEventListener("pointerdown", () => {
      uiState.seeking = true;
    });
    els.transportSeek.addEventListener("change", async () => {
      const ms = Number(els.transportSeek.value);
      uiState.seeking = false;
      try {
        const pb = await client.playerControl("seek", ms);
        applyPlaybackState(pb);
      } catch (_err) {
        // Ignore
      }
    });
  }

  els.playerClose.addEventListener("click", closeLocalPlayer);

  if (els.transportOpenListening) {
    els.transportOpenListening.addEventListener("click", () => setView("listening"));
  }
  if (els.transportExpandBtn) {
    els.transportExpandBtn.addEventListener("click", () => setView("listening"));
  }
  if (els.viewBackBtn) {
    els.viewBackBtn.addEventListener("click", () => setView("library"));
  }
  function isEditableTarget(target) {
    if (!target || typeof target.tagName !== "string") {
      return false;
    }
    const tag = target.tagName.toUpperCase();
    return (
      tag === "INPUT" ||
      tag === "TEXTAREA" ||
      tag === "SELECT" ||
      Boolean(target.isContentEditable)
    );
  }

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && uiState.view === "listening") {
      event.preventDefault();
      setView("library");
      return;
    }
    if ((event.ctrlKey || event.metaKey) && !event.shiftKey && event.key.toLowerCase() === "k") {
      event.preventDefault();
      setView("library");
      if (els.searchInput) {
        els.searchInput.focus();
        els.searchInput.select();
      }
      return;
    }
    if (isEditableTarget(event.target)) {
      return;
    }
    if (event.altKey && !event.ctrlKey && !event.metaKey && event.key === "ArrowRight") {
      event.preventDefault();
      handleManualNext();
      return;
    }
    if (event.altKey && !event.ctrlKey && !event.metaKey && event.key === "ArrowLeft") {
      event.preventDefault();
      if (playback) {
        const capsPrev = Boolean(
          uiState.playback && uiState.playback.capabilities && uiState.playback.capabilities.previous
        );
        playback.goPrevious({ capabilitiesPrevious: capsPrev }).then(() => renderQueue());
      }
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.shiftKey) {
      const k = event.key.toLowerCase();
      if (k === "l") {
        event.preventDefault();
        toggleQueue();
        return;
      }
      if (k === "s" && playback) {
        event.preventDefault();
        const on = playback.toggleShuffle();
        els.liveStatus.textContent = on
          ? "Lecture aléatoire activée."
          : "Lecture aléatoire désactivée.";
        return;
      }
      if (k === "r" && playback) {
        event.preventDefault();
        const mode = playback.cycleRepeat();
        const label =
          mode === "one"
            ? "Répétition du titre activée."
            : mode === "all"
              ? "Répétition de la file activée."
              : "Répétition désactivée.";
        els.liveStatus.textContent = label;
        return;
      }
    }
    if (
      event.code === "Space" &&
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey &&
      !event.shiftKey
    ) {
      const tag = event.target && event.target.tagName ? event.target.tagName.toUpperCase() : "";
      if (tag === "BUTTON" || tag === "A" || tag === "SUMMARY") {
        return;
      }
      const caps = (uiState.playback && uiState.playback.capabilities) || {};
      if (caps.playPause) {
        event.preventDefault();
        client.playerControl("toggle").then(applyPlaybackState).catch(() => {});
      }
    }
  });

  if (els.queueNextAction) {
    els.queueNextAction.addEventListener("click", handleManualNext);
  }

  if (els.lyricsBody && els.lyricsFollowBtn) {
    els.lyricsBody.addEventListener("scroll", () => {
      if (Date.now() < uiState.lyricsProgrammaticScrollUntil) return;
      if (uiState.lyrics && uiState.lyrics.format !== "plain" && uiState.lyricsFollowLive) {
        uiState.lyricsFollowLive = false;
        els.lyricsFollowBtn.hidden = false;
      }
    }, { passive: true });
    els.lyricsFollowBtn.addEventListener("click", () => {
      uiState.lyricsFollowLive = true;
      els.lyricsFollowBtn.hidden = true;
      const nodes = els.lyricsBody.querySelectorAll(".lyric-line");
      if (uiState.activeLyricIdx >= 0 && nodes[uiState.activeLyricIdx]) {
        const reduced = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        uiState.lyricsProgrammaticScrollUntil = Date.now() + 650;
        nodes[uiState.activeLyricIdx].scrollIntoView({
          behavior: reduced ? "auto" : "smooth",
          block: "center",
        });
      }
    });
  }

  if (els.lyricsImportBtn && els.lyricsFileInput) {
    els.lyricsImportBtn.addEventListener("click", () => {
      els.lyricsFileInput.value = "";
      els.lyricsFileInput.click();
    });
    els.lyricsFileInput.addEventListener("change", () => {
      const file = els.lyricsFileInput.files && els.lyricsFileInput.files[0];
      if (!file) return;
      if (file.size > 262144) {
        els.liveStatus.textContent = "Fichier de paroles trop volumineux (max 256 Ko).";
        return;
      }
      const reader = new FileReader();
      reader.onload = () => {
        const parsed = parseLyricsDocument(String(reader.result || ""), { source: "user_import" });
        if (!parsed) {
          els.liveStatus.textContent = "Aucune ligne de paroles valide trouvée dans ce fichier.";
          return;
        }
        uiState.lyrics = parsed;
        uiState.activeLyricIdx = -1;
        renderLyrics(uiState.playback ? uiState.playback.positionMs : 0);
        els.liveStatus.textContent = "Paroles importées (" + parsed.format + ").";
      };
      reader.onerror = () => {
        els.liveStatus.textContent = "Impossible de lire le fichier de paroles.";
      };
      reader.readAsText(file, "utf-8");
    });
  }

  els.queueToggle.addEventListener("click", toggleQueue);
  if (els.queueOpenBtn) {
    els.queueOpenBtn.addEventListener("click", toggleQueue);
  }
  if (els.listeningQueueBtn) {
    els.listeningQueueBtn.addEventListener("click", toggleQueue);
  }

  if (els.queueSkipLink) {
    els.queueSkipLink.addEventListener("click", (event) => {
      if (uiState.queueCollapsed) {
        event.preventDefault();
        uiState.queueCollapsed = false;
        syncQueueLayout();
        if (els.queuePanel) {
          els.queuePanel.focus();
        }
      }
    });
  }

  window.addEventListener("resize", () => {
    syncQueueLayout();
  });

  // Restauration de session persistante (sans lecture automatique).
  const savedSession = libraryStore.loadSession();
  if (savedSession) {
    if (Array.isArray(savedSession.queueEntries) && savedSession.queueEntries.length > 0 && queue.snapshot().entries.length === 0) {
      savedSession.queueEntries.forEach((savedTrack, idx) => {
        const added = queue.add(savedTrack);
        if (savedSession.queueIndex === idx) {
          playlists.markEntryCurrent(added.entryId);
        }
      });
    }
    if (savedSession.currentTrack && !uiState.localTrack) {
      uiState.localTrack = { ...savedSession.currentTrack };
      uiState.localOriginLabel = "Session précédente";
    }
    if (playback) {
      playback.setShuffle(savedSession.shuffle);
      playback.setRepeat(savedSession.repeat);
    }
  }

  syncQueueLayout();
  syncSourceNav();
  renderQueue();
  renderAll(controller.getSnapshot());
  client.playerState().then(applyPlaybackState).catch(() => {});
}

if (typeof document !== "undefined" && document.getElementById("studio-main")) {
  mountStudioUi();
}

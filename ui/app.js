/* RMusic Studio — Contrôleur de recherche, compte et interface locale (T11). */
import {
  createStudioClient,
  errorMessageFor,
  MAX_QUERY_CHARS,
  normalizeErrorCode,
} from "./client.js";
import { createPlaylistsController } from "./playlists.js";
import { createSessionQueue } from "./queue.js";

const COMPACT_BREAKPOINT = 1099;

/**
 * Crée un contrôleur asynchrone sans dépendance au DOM.
 * Ignore toute réponse tardive après une nouvelle recherche, une sélection
 * concurrente ou une déconnexion.
 */
export function createStudioController(client, onChange = () => {}) {
  let sessionEpoch = 0;
  let searchEpoch = 0;
  let selectEpoch = 0;

  const state = {
    connected: false,
    connecting: false,
    busy: false,
    catalogSource: "search", // "search" | "playlist"
    lastQuery: "",
    searchResults: [],
    searchNext: null,
    selectedTrack: null,
    playlists: [],
    playlistsNext: null,
    selectedPlaylistRef: null,
    errorCode: null,
    errorMessage: null,
    notice: "Connectez-vous pour rechercher ou consulter vos playlists.",
  };

  function emit() {
    onChange(getSnapshot());
  }

  function getSnapshot() {
    return {
      connected: state.connected,
      connecting: state.connecting,
      busy: state.busy,
      catalogSource: state.catalogSource,
      lastQuery: state.lastQuery,
      searchResults: state.searchResults.slice(),
      searchNext: state.searchNext,
      selectedTrack: state.selectedTrack ? { ...state.selectedTrack } : null,
      playlists: state.playlists.slice(),
      playlistsNext: state.playlistsNext,
      selectedPlaylistRef: state.selectedPlaylistRef,
      errorCode: state.errorCode,
      errorMessage: state.errorMessage,
      notice: state.notice,
    };
  }

  function purgeLocalSession(reasonMessage) {
    sessionEpoch += 1;
    searchEpoch += 1;
    selectEpoch += 1;
    state.connected = false;
    state.connecting = false;
    state.busy = false;
    state.catalogSource = "search";
    state.lastQuery = "";
    state.searchResults = [];
    state.searchNext = null;
    state.selectedTrack = null;
    state.playlists = [];
    state.playlistsNext = null;
    state.selectedPlaylistRef = null;
    state.notice = reasonMessage;
  }

  function applyError(code) {
    const normalized = normalizeErrorCode(code);
    state.errorCode = normalized;
    state.errorMessage = errorMessageFor(normalized);
    if (normalized === "signed_out") {
      purgeLocalSession(state.errorMessage);
    } else {
      state.busy = false;
      state.notice = state.errorMessage;
    }
    return normalized;
  }

  async function connect() {
    if (state.connecting) {
      return { dropped: true };
    }
    const opEpoch = ++sessionEpoch;
    searchEpoch += 1;
    selectEpoch += 1;
    state.busy = true;
    state.connecting = true;
    state.errorCode = null;
    state.errorMessage = null;
    state.notice = "Terminez la connexion dans votre navigateur.";
    emit();

    try {
      await client.connect();
      if (opEpoch !== sessionEpoch) {
        return { dropped: true };
      }
      state.connected = true;
      state.connecting = false;
      state.busy = false;
      state.notice = "Connecté en lecture seule (mémoire uniquement).";
      emit();
      return { ok: true };
    } catch (err) {
      if (opEpoch !== sessionEpoch) {
        return { dropped: true };
      }
      state.connecting = false;
      const code = applyError(err);
      if (code === "offline") {
        state.errorMessage =
          "Connexion impossible : vérifiez la configuration locale OAuth Desktop et votre connexion réseau.";
        state.notice = state.errorMessage;
      }
      emit();
      return { ok: false, code };
    }
  }

  async function disconnect() {
    // Purge locale immédiate pour éviter tout affichage ou sélection périmée.
    purgeLocalSession("Déconnecté. Résultats, playlists et lecteur purgés.");
    const opSession = sessionEpoch;
    state.errorCode = null;
    state.errorMessage = null;
    emit();

    try {
      await client.disconnect();
      return { ok: true };
    } catch (err) {
      if (opSession !== sessionEpoch) {
        return { dropped: true };
      }
      const code = normalizeErrorCode(err);
      state.notice = "Session locale purgée. " + errorMessageFor(code);
      emit();
      return { ok: false, code };
    }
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

    if (!state.connected) {
      applyError("signed_out");
      emit();
      return { ok: false, code: "signed_out" };
    }

    const opSession = sessionEpoch;
    const opSearch = ++searchEpoch;
    state.busy = true;
    state.catalogSource = "search";
    state.lastQuery = query;
    state.errorCode = null;
    state.errorMessage = null;
    state.notice = "Recherche en cours pour « " + query + " »…";
    emit();

    try {
      const page = await client.search(query, cursor);
      if (opSession !== sessionEpoch || opSearch !== searchEpoch) {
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
      if (opSession !== sessionEpoch || opSearch !== searchEpoch) {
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
    if (!state.connected) {
      applyError("signed_out");
      emit();
      return { ok: false, code: "signed_out" };
    }

    const opSession = sessionEpoch;
    const opSelect = ++selectEpoch;
    state.errorCode = null;
    state.errorMessage = null;
    state.notice = "Ouverture de « " + track.title + " » dans le lecteur intégré…";
    emit();

    try {
      await client.select(track.trackRef, bounds);
      if (opSession !== sessionEpoch || opSelect !== selectEpoch) {
        return { dropped: true };
      }
      state.selectedTrack = { ...track };
      state.notice = "Lecteur intégré prêt pour « " + track.title + " ».";
      emit();
      return { ok: true };
    } catch (err) {
      if (opSession !== sessionEpoch || opSelect !== selectEpoch) {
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
    connect,
    disconnect,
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
    catalogSource: "search", // "search" | "playlist"
    queueCollapsed: window.innerWidth <= COMPACT_BREAKPOINT,
    userToggledQueue: false,
    pendingFocusKey: null,
    playlistNotice: "",
  };

  const els = {
    main,
    searchForm: document.getElementById("search-form"),
    searchInput: document.getElementById("search-input"),
    searchSubmit: document.getElementById("search-submit"),
    accountBadge: document.getElementById("account-badge"),
    accountToggle: document.getElementById("account-toggle"),
    liveStatus: document.getElementById("live-status"),
    queueToggle: document.getElementById("queue-toggle"),
    playlistsPanel: document.getElementById("playlists-panel"),
    playlistsCount: document.getElementById("playlists-count"),
    playlistsBody: document.getElementById("playlists-body"),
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
    catalogQueueAll: document.querySelector(".js-catalog-queue-all"),
    queuePanel: document.getElementById("queue-panel"),
    queueCount: document.getElementById("queue-count"),
    queueBody: document.getElementById("queue-body"),
    queueNextAction: document.querySelector(".js-queue-next-action"),
    queueSkipLink: document.querySelector('.skip-link[href="#queue-panel"]'),
  };

  function describePlaylistsNotice(plSnap) {
    if (plSnap.errorMessage) {
      return plSnap.errorMessage;
    }
    if (plSnap.loadingTracks) {
      return "Chargement de la playlist…";
    }
    if (plSnap.loadingLists) {
      return "Chargement des playlists…";
    }
    if (uiState.catalogSource === "playlist" && plSnap.activePlaylistRef) {
      const prefix = plSnap.activePlaylistTitle ? plSnap.activePlaylistTitle + " : " : "";
      return prefix + plSnap.tracks.length + " titre(s).";
    }
    if (plSnap.playlists.length > 0) {
      return plSnap.playlists.length + " playlist(s) chargée(s).";
    }
    return "";
  }

  const client = createStudioClient();
  const queue = createSessionQueue();
  const playlists = createPlaylistsController(client, queue, (plSnap) => {
    if (plSnap.errorCode === "signed_out" && controller.getSnapshot().connected) {
      uiState.catalogSource = "search";
      uiState.playlistNotice = "";
      controller.disconnect();
      return;
    }
    uiState.playlistNotice = describePlaylistsNotice(plSnap);
    renderAll(controller.getSnapshot());
  });
  const controller = createStudioController(client, (snapshot) => {
    uiState.playlistNotice = "";
    if (!snapshot.connected) {
      uiState.catalogSource = "search";
      playlists.purge();
      uiState.playlistNotice = "";
      renderAll(snapshot);
      return;
    }
    renderAll(snapshot);
  });

  function clearChildren(node) {
    while (node.firstChild) {
      node.removeChild(node.firstChild);
    }
  }

  function el(tag, className, text) {
    const node = document.createElement(tag);
    if (className) {
      node.className = className;
    }
    if (typeof text === "string") {
      node.textContent = text;
    }
    return node;
  }

  function createStateCard(title, description, buttonLabel, onAction) {
    const card = el("div", "state-block");
    card.appendChild(el("p", "state-title", title));
    if (description) {
      card.appendChild(el("p", "state-text", description));
    }
    if (buttonLabel && onAction) {
      const btn = el("button", "btn-text-action", buttonLabel);
      btn.type = "button";
      btn.addEventListener("click", onAction);
      card.appendChild(btn);
    }
    return card;
  }

  function createErrorCard(title, description, buttonLabel, onAction) {
    const card = el("div", "error-block");
    card.appendChild(el("p", "error-title", title));
    card.appendChild(el("p", "error-text", description));
    if (buttonLabel && onAction) {
      const btn = el("button", "btn-text-action", buttonLabel);
      btn.type = "button";
      btn.addEventListener("click", onAction);
      card.appendChild(btn);
    }
    return card;
  }

  function formatIndex(index) {
    return String(index + 1).padStart(2, "0");
  }

  function createThumb(thumbnail, label, extraClass) {
    const frame = el("span", "thumb-frame " + extraClass);
    frame.setAttribute("aria-hidden", "true");
    if (
      typeof thumbnail === "string" &&
      (thumbnail.startsWith("data:image/jpeg;base64,") ||
        thumbnail.startsWith("data:image/png;base64,") ||
        thumbnail.startsWith("data:image/webp;base64,"))
    ) {
      const img = document.createElement("img");
      img.className = "thumb-img";
      img.src = thumbnail;
      img.alt = "";
      img.decoding = "async";
      frame.appendChild(img);
    } else {
      const initial = (typeof label === "string" && label.trim().charAt(0).toUpperCase()) || "♪";
      frame.appendChild(el("span", "thumb-monogram", initial));
    }
    return frame;
  }

  function getEmbedBounds() {
    if (!els.playerEmbedMount) {
      return null;
    }
    const rect = els.playerEmbedMount.getBoundingClientRect();
    if (rect.width < 200 || rect.height < 150) {
      return null;
    }
    return {
      x: Math.max(0, rect.left),
      y: Math.max(0, rect.top),
      width: rect.width,
      height: rect.height,
    };
  }

  let resizeRaf = 0;
  function schedulePlayerSync() {
    if (!controller.getSnapshot().selectedTrack || !els.playerEmbedMount) {
      return;
    }
    if (resizeRaf) {
      cancelAnimationFrame(resizeRaf);
    }
    resizeRaf = requestAnimationFrame(() => {
      resizeRaf = 0;
      const bounds = getEmbedBounds();
      if (bounds && typeof client.resizePlayer === "function") {
        client.resizePlayer(bounds).catch(() => {});
      }
    });
  }

  function syncQueueLayout() {
    if (
      uiState.queueCollapsed &&
      els.queuePanel &&
      document.activeElement &&
      els.queuePanel.contains(document.activeElement)
    ) {
      els.queueToggle.focus();
    }
    els.main.setAttribute("data-queue-collapsed", uiState.queueCollapsed ? "true" : "false");
    els.queueToggle.setAttribute("aria-expanded", uiState.queueCollapsed ? "false" : "true");
    els.queueToggle.textContent = uiState.queueCollapsed ? "Afficher la file" : "Masquer la file";
    schedulePlayerSync();
  }

  function renderAccount(snapshot) {
    els.accountBadge.setAttribute("data-connected", snapshot.connected ? "true" : "false");
    els.accountBadge.textContent = snapshot.connected ? "Connecté" : "Déconnecté";
    els.accountToggle.setAttribute("aria-pressed", snapshot.connected ? "true" : "false");
    els.accountToggle.setAttribute("data-connecting", snapshot.connecting ? "true" : "false");
    els.accountToggle.textContent = snapshot.connecting
      ? "Annuler la connexion"
      : snapshot.connected ? "Se déconnecter" : "Se connecter";
    els.searchSubmit.disabled = snapshot.busy;
  }

  function renderPlayerSlot(snapshot) {
    if (!snapshot.selectedTrack) {
      const closeHadFocus = document.activeElement === els.playerClose;
      els.playerSlot.setAttribute("data-has-track", "false");
      if (els.playerSlotThumb) {
        clearChildren(els.playerSlotThumb);
        els.playerSlotThumb.hidden = true;
      }
      els.playerSlotEyebrow.hidden = true;
      els.playerSlotEyebrow.textContent = "Titre sélectionné";
      els.playerSlotTitle.textContent = "On écoute quoi\u202f?";
      els.playerSlotChannel.hidden = false;
      els.playerSlotChannel.textContent = snapshot.connected
        ? "Recherchez un titre ou choisissez une playlist."
        : "Connectez-vous pour rechercher un titre ou ouvrir vos playlists.";
      els.playerClose.disabled = true;
      els.playerClose.hidden = true;
      if (closeHadFocus && els.playerSlot) {
        els.playerSlot.focus();
      }
      return;
    }

    els.playerSlot.setAttribute("data-has-track", "true");
    if (els.playerSlotThumb) {
      clearChildren(els.playerSlotThumb);
      els.playerSlotThumb.appendChild(
        createThumb(
          snapshot.selectedTrack.thumbnail,
          snapshot.selectedTrack.title,
          "thumb-stage"
        )
      );
      els.playerSlotThumb.hidden = false;
    }
    els.playerSlotEyebrow.hidden = false;
    els.playerSlotEyebrow.textContent = "Titre sélectionné";
    els.playerSlotTitle.textContent = snapshot.selectedTrack.title;
    const channel = typeof snapshot.selectedTrack.channel === "string"
      ? snapshot.selectedTrack.channel.trim()
      : "";
    els.playerSlotChannel.hidden = channel.length === 0;
    els.playerSlotChannel.textContent = channel;
    els.playerClose.disabled = false;
    els.playerClose.hidden = false;
    schedulePlayerSync();
  }

  function captureContainerFocus(container) {
    const active = document.activeElement;
    if (!container || !active || !container.contains(active)) {
      return null;
    }
    return {
      playlistRef: active.getAttribute("data-playlist-ref"),
      trackRef: active.getAttribute("data-track-ref"),
      trackIndex: active.getAttribute("data-track-index"),
      queueTrackIndex: active.getAttribute("data-queue-track-index"),
      pagination: active.classList.contains("pagination-btn"),
      stateAction: active.classList.contains("btn-text-action"),
    };
  }

  function restorePlaylistsFocus(saved) {
    if (!saved || !els.playlistsBody) {
      return;
    }
    let target = null;
    if (saved.playlistRef) {
      const buttons = els.playlistsBody.querySelectorAll(".playlist-btn");
      for (const btn of buttons) {
        if (btn.getAttribute("data-playlist-ref") === saved.playlistRef && !btn.disabled) {
          target = btn;
          break;
        }
      }
    }
    if (!target && saved.pagination) {
      const more = els.playlistsBody.querySelector(".pagination-btn:not(:disabled)");
      if (more) {
        target = more;
      } else {
        const buttons = els.playlistsBody.querySelectorAll(".playlist-btn:not(:disabled)");
        target = buttons.length > 0 ? buttons[buttons.length - 1] : null;
      }
    }
    if (!target && saved.stateAction) {
      target =
        els.playlistsBody.querySelector(".playlist-btn:not(:disabled)") ||
        els.playlistsBody.querySelector(".btn-text-action:not(:disabled)");
    }
    if (!target) {
      target =
        els.playlistsBody.querySelector("button:not(:disabled)") || els.playlistsPanel;
    }
    if (target) {
      target.focus();
    }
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

  function renderPlaylists(snapshot) {
    const savedFocus = captureContainerFocus(els.playlistsBody);
    clearChildren(els.playlistsBody);
    const plSnap = playlists.getSnapshot();
    els.playlistsCount.textContent = String(plSnap.playlists.length);
    if (els.playlistsPanel) {
      els.playlistsPanel.setAttribute("aria-busy", plSnap.loadingLists ? "true" : "false");
    }

    if (!snapshot.connected) {
      els.playlistsBody.appendChild(
        createStateCard(
          "Retrouvez vos playlists",
          "Connectez-vous pour accéder à votre bibliothèque musicale.",
          "Se connecter",
          () => controller.connect()
        )
      );
      restorePlaylistsFocus(savedFocus);
      return;
    }

    if (plSnap.errorMessage) {
      els.playlistsBody.appendChild(
        createErrorCard(
          "Playlists indisponibles",
          plSnap.errorMessage,
          "Réessayer",
          () => playlists.loadPlaylists(null)
        )
      );
      restorePlaylistsFocus(savedFocus);
      return;
    }

    if (plSnap.playlists.length === 0) {
      els.playlistsBody.appendChild(
        createStateCard(
          plSnap.loadingLists ? "Chargement…" : "Aucune playlist",
          plSnap.loadingLists
            ? "Récupération de vos playlists."
            : "Vos playlists apparaîtront ici.",
          plSnap.loadingLists ? null : "Charger les playlists",
          plSnap.loadingLists ? null : () => playlists.loadPlaylists(null)
        )
      );
      restorePlaylistsFocus(savedFocus);
      return;
    }

    const list = el("ul", "playlist-list");
    for (const pl of plSnap.playlists) {
      const li = document.createElement("li");
      const btn = el("button", "playlist-btn");
      btn.type = "button";
      btn.setAttribute("data-playlist-ref", pl.playlistRef);
      const isSelected =
        uiState.catalogSource === "playlist" && plSnap.activePlaylistRef === pl.playlistRef;
      btn.setAttribute("aria-current", isSelected ? "true" : "false");
      btn.appendChild(createThumb(pl.thumbnail, pl.title, "thumb-playlist"));
      btn.appendChild(el("span", "playlist-title", pl.title));
      btn.addEventListener("click", () => {
        uiState.catalogSource = "playlist";
        playlists.openPlaylist(pl.playlistRef, null);
      });
      li.appendChild(btn);
      list.appendChild(li);
    }
    els.playlistsBody.appendChild(list);

    if (plSnap.playlistsNext) {
      const moreBtn = el("button", "btn-text-action pagination-btn", "Charger plus de playlists");
      moreBtn.type = "button";
      moreBtn.disabled = plSnap.loadingLists;
      moreBtn.addEventListener("click", () => playlists.loadPlaylists(plSnap.playlistsNext));
      els.playlistsBody.appendChild(moreBtn);
    }

    els.playlistsBody.appendChild(
      el(
        "p",
        "session-hint",
        "Lecture seule en mémoire. Pour révoquer un accès Google, ouvrez les paramètres de votre compte."
      )
    );
    restorePlaylistsFocus(savedFocus);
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

  function renderCatalog(snapshot) {
    const savedFocus = captureContainerFocus(els.catalogBody);
    const queueAllHadFocus = document.activeElement === els.catalogQueueAll;
    clearChildren(els.catalogBody);
    const plSnap = playlists.getSnapshot();
    const isPlaylist = uiState.catalogSource === "playlist";
    const items = isPlaylist ? plSnap.tracks : snapshot.searchResults;
    const nextCursor = isPlaylist ? plSnap.tracksNext : snapshot.searchNext;
    const errorMessage = isPlaylist ? plSnap.errorMessage : snapshot.errorMessage;
    const errorCode = isPlaylist ? plSnap.errorCode : snapshot.errorCode;
    const isBusy = isPlaylist ? plSnap.loadingTracks : snapshot.busy;

    if (els.catalogPanel) {
      els.catalogPanel.setAttribute("aria-busy", isBusy ? "true" : "false");
    }
    if (els.catalogQueueAll) {
      els.catalogQueueAll.hidden = !(isPlaylist && items.length > 0 && !errorMessage);
      if (queueAllHadFocus && els.catalogQueueAll.hidden && els.catalogPanel) {
        els.catalogPanel.focus();
      }
    }

    els.catalogHeading.textContent = isPlaylist
      ? plSnap.activePlaylistTitle || "Playlist"
      : "Résultats";

    if (errorMessage) {
      els.catalogCount.textContent = "0";
      const canRetry =
        errorCode === "signed_out" ||
        (errorCode === "offline" && !snapshot.connected) ||
        (isPlaylist && Boolean(plSnap.activePlaylistRef)) ||
        (!isPlaylist && Boolean(snapshot.lastQuery));
      const errTitle =
        errorCode === "offline" && !snapshot.connected
          ? "Connexion impossible"
          : "Action impossible";
      els.catalogBody.appendChild(
        createErrorCard(
          errTitle,
          errorMessage,
          canRetry ? (errorCode === "signed_out" ? "Se connecter" : "Réessayer") : null,
          canRetry
            ? () => {
                if (errorCode === "signed_out" || (errorCode === "offline" && !snapshot.connected)) {
                  controller.connect();
                } else if (isPlaylist && plSnap.activePlaylistRef) {
                  playlists.openPlaylist(plSnap.activePlaylistRef, null);
                } else if (snapshot.lastQuery) {
                  controller.search(snapshot.lastQuery);
                }
              }
            : null
        )
      );
      restoreCatalogFocus(savedFocus);
      return;
    }

    if (isBusy && items.length === 0) {
      els.catalogCount.textContent = "…";
      els.catalogBody.appendChild(
        createStateCard(
          isPlaylist ? "Chargement…" : "Recherche en cours…",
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
      if (!isPlaylist && !snapshot.connected) {
        els.catalogBody.appendChild(
          createStateCard(
            "Trouvez votre prochain morceau",
            "Connectez-vous pour rechercher un titre ou parcourir vos playlists.",
            null,
            null
          )
        );
        restoreCatalogFocus(savedFocus);
        return;
      }
      els.catalogBody.appendChild(
        createStateCard(
          isPlaylist
            ? "Playlist vide"
            : snapshot.lastQuery
              ? "Aucun résultat"
              : "Trouvez votre prochain morceau",
          isPlaylist
            ? "Aucun titre disponible dans cette playlist."
            : snapshot.lastQuery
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
      const isActive =
        Boolean(snapshot.selectedTrack && snapshot.selectedTrack.trackRef === track.trackRef);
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
      mainBtn.appendChild(createThumb(track.thumbnail, track.title, "thumb-track"));

      const meta = el("span", "track-meta");
      meta.appendChild(el("span", "track-title", track.title));
      const channelText = typeof track.channel === "string" ? track.channel.trim() : "";
      const subText = isUnavailable
        ? channelText
          ? channelText + " · Indisponible"
          : "Indisponible"
        : channelText;
      if (subText) {
        meta.appendChild(el("span", "track-sub", subText));
      }
      mainBtn.appendChild(meta);

      const durationText = typeof track.duration === "string" ? track.duration.trim() : "";
      if (durationText) {
        mainBtn.appendChild(el("span", "track-duration", durationText));
      }

      mainBtn.addEventListener("click", () => {
        els.playerSlot.setAttribute("data-has-track", "true");
        controller.selectTrack(track, getEmbedBounds());
      });
      li.appendChild(mainBtn);

      const queueBtn = el("button", "track-queue-btn", "+ File");
      queueBtn.type = "button";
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
      moreBtn.addEventListener("click", () => {
        if (isPlaylist && plSnap.activePlaylistRef) {
          playlists.openPlaylist(plSnap.activePlaylistRef, nextCursor);
        } else {
          controller.search(snapshot.lastQuery, nextCursor);
        }
      });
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
    const candidate = playlists.peekNextCandidate();
    if (!candidate) {
      els.liveStatus.textContent = "Aucun titre lisible suivant dans la file.";
      return;
    }
    els.playerSlot.setAttribute("data-has-track", "true");
    const res = await controller.selectTrack(candidate.track, getEmbedBounds());
    if (res && res.ok) {
      playlists.markEntryCurrent(candidate.entryId);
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

    if (els.queueNextAction) {
      els.queueNextAction.hidden = qSnap.entries.length === 0;
      els.queueNextAction.disabled = playlists.peekNextCandidate() === null;
    }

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
    let focusTarget = null;

    qSnap.entries.forEach((entry, index) => {
      const track = entry.track;
      const isUnavailable = track.availability === "unavailable";
      const isCurrent = plSnap.currentEntryId === entry.entryId;
      const li = el("li", "queue-row");
      li.setAttribute("data-unavailable", isUnavailable ? "true" : "false");
      li.setAttribute("data-current", isCurrent ? "true" : "false");

      li.appendChild(el("span", "queue-index", formatIndex(index)));
      li.appendChild(createThumb(track.thumbnail, track.title, "thumb-queue"));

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
  }

  function renderAll(snapshot) {
    els.liveStatus.textContent = uiState.playlistNotice || snapshot.notice;
    renderAccount(snapshot);
    renderPlayerSlot(snapshot);
    renderPlaylists(snapshot);
    renderCatalog(snapshot);
    renderQueue();
  }

  els.searchForm.addEventListener("submit", (event) => {
    event.preventDefault();
    uiState.catalogSource = "search";
    uiState.playlistNotice = "";
    controller.search(els.searchInput.value, null);
  });

  els.accountToggle.addEventListener("click", () => {
    const { connected, connecting } = controller.getSnapshot();
    if (connected || connecting) {
      controller.disconnect();
    } else {
      controller.connect();
    }
  });

  els.playerClose.addEventListener("click", () => {
    controller.closePlayer();
  });

  if (els.catalogQueueAll) {
    els.catalogQueueAll.addEventListener("click", () => {
      const res = playlists.prepareQueueFromPlaylist({ replace: false });
      const suffix =
        res.unavailableCount > 0
          ? " (" + res.unavailableCount + " indisponible(s) signalée(s))"
          : "";
      els.liveStatus.textContent =
        res.added + " titre(s) ajouté(s) à la file" + suffix + ".";
      renderQueue();
    });
  }

  if (els.queueNextAction) {
    els.queueNextAction.addEventListener("click", handleManualNext);
  }

  els.queueToggle.addEventListener("click", () => {
    uiState.queueCollapsed = !uiState.queueCollapsed;
    uiState.userToggledQueue = true;
    syncQueueLayout();
  });

  if (els.queueSkipLink) {
    els.queueSkipLink.addEventListener("click", (event) => {
      if (uiState.queueCollapsed) {
        event.preventDefault();
        uiState.queueCollapsed = false;
        uiState.userToggledQueue = true;
        syncQueueLayout();
        if (els.queuePanel) {
          els.queuePanel.focus();
        }
      }
    });
  }

  window.addEventListener("resize", () => {
    const shouldCollapse = window.innerWidth <= COMPACT_BREAKPOINT;
    if (shouldCollapse && !uiState.queueCollapsed && !uiState.userToggledQueue) {
      uiState.queueCollapsed = true;
      syncQueueLayout();
    } else if (!shouldCollapse && uiState.queueCollapsed && !uiState.userToggledQueue) {
      uiState.queueCollapsed = false;
      syncQueueLayout();
    } else {
      schedulePlayerSync();
    }
  });

  if (typeof ResizeObserver === "function" && els.playerEmbedMount) {
    const observer = new ResizeObserver(() => schedulePlayerSync());
    observer.observe(els.playerEmbedMount);
  }

  syncQueueLayout();
  renderQueue();
  renderAll(controller.getSnapshot());
}

if (typeof document !== "undefined" && document.getElementById("studio-main")) {
  mountStudioUi();
}

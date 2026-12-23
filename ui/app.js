/* RMusic Studio — Contrôleur de recherche, compte et interface locale (T11). */
import {
  createStudioClient,
  errorMessageFor,
  MAX_QUERY_CHARS,
  normalizeErrorCode,
} from "./client.js";
import { createPlaylistsController } from "./playlists.js";
import { createSessionQueue } from "./queue.js";

const COMPACT_BREAKPOINT = 1024;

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

  async function selectTrack(track) {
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
    state.notice = "Ouverture de « " + track.title + " » dans la zone lecteur…";
    emit();

    try {
      await client.select(track.trackRef);
      if (opSession !== sessionEpoch || opSelect !== selectEpoch) {
        return { dropped: true };
      }
      state.selectedTrack = { ...track };
      state.notice = "Lecteur préparé pour « " + track.title + " » (sans quitter RMusic).";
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
    playlistsCount: document.getElementById("playlists-count"),
    playlistsBody: document.getElementById("playlists-body"),
    playerSlot: document.getElementById("player-slot"),
    playerSlotEyebrow: document.getElementById("player-slot-eyebrow"),
    playerSlotTitle: document.getElementById("player-slot-title"),
    playerSlotChannel: document.getElementById("player-slot-channel"),
    playerMetaNote: document.getElementById("player-meta-note"),
    playerClose: document.getElementById("player-close"),
    catalogHeading: document.getElementById("catalog-heading"),
    catalogCount: document.getElementById("catalog-count"),
    catalogBody: document.getElementById("catalog-body"),
    queueCount: document.getElementById("queue-count"),
    queueBody: document.getElementById("queue-body"),
    stateButtons: Array.from(document.querySelectorAll("[data-state-btn]")),
  };

  const client = createStudioClient();
  const queue = createSessionQueue();
  const playlists = createPlaylistsController(client, queue, (plSnap) => {
    if (plSnap.errorCode === "signed_out" && controller.getSnapshot().connected) {
      uiState.catalogSource = "search";
      controller.disconnect();
      return;
    }
    renderAll(controller.getSnapshot());
  });
  const controller = createStudioController(client, (snapshot) => {
    if (!snapshot.connected) {
      uiState.catalogSource = "search";
      playlists.purge();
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
    const card = el("div", "state-card");
    card.appendChild(el("p", "state-card-title", title));
    card.appendChild(el("p", "state-card-text", description));
    if (buttonLabel && onAction) {
      const btn = el("button", "btn btn-sm", buttonLabel);
      btn.type = "button";
      btn.addEventListener("click", onAction);
      card.appendChild(btn);
    }
    return card;
  }

  function createErrorCard(title, description, buttonLabel, onAction) {
    const card = el("div", "error-card");
    card.setAttribute("role", "alert");
    card.appendChild(el("p", "error-card-title", title));
    card.appendChild(el("p", "error-card-text", description));
    if (buttonLabel && onAction) {
      const btn = el("button", "btn btn-sm", buttonLabel);
      btn.type = "button";
      btn.addEventListener("click", onAction);
      card.appendChild(btn);
    }
    return card;
  }

  function syncQueueLayout() {
    els.main.setAttribute("data-queue-collapsed", uiState.queueCollapsed ? "true" : "false");
    els.queueToggle.setAttribute("aria-expanded", uiState.queueCollapsed ? "false" : "true");
    els.queueToggle.textContent = uiState.queueCollapsed ? "Afficher la file" : "Replier la file";
  }

  function renderAccount(snapshot) {
    els.accountBadge.setAttribute("data-connected", snapshot.connected ? "true" : "false");
    els.accountBadge.textContent = snapshot.connected ? "Connecté" : "Déconnecté";
    els.accountToggle.setAttribute("aria-pressed", snapshot.connected ? "true" : "false");
    els.accountToggle.textContent = snapshot.connecting
      ? "Annuler la connexion"
      : snapshot.connected ? "Se déconnecter" : "Se connecter";
    els.searchSubmit.disabled = snapshot.busy;
  }

  function renderPlayerSlot(snapshot) {
    if (!snapshot.selectedTrack) {
      els.playerSlot.setAttribute("data-has-track", "false");
      els.playerSlotEyebrow.textContent = "En attente de sélection";
      els.playerSlotTitle.textContent = "Aucun titre sélectionné";
      els.playerSlotChannel.textContent =
        "Choisissez un titre dans les résultats pour préparer cette zone.";
      els.playerMetaNote.textContent =
        "Contrôles et attribution officiels préservés ici, sans superposition.";
      els.playerClose.disabled = true;
      return;
    }

    els.playerSlot.setAttribute("data-has-track", "true");
    els.playerSlotEyebrow.textContent = "Lecteur officiel · RMusic";
    els.playerSlotTitle.textContent = snapshot.selectedTrack.title;
    els.playerSlotChannel.textContent = snapshot.selectedTrack.channel;
    els.playerMetaNote.textContent =
      "Zone réservée active pour « " + snapshot.selectedTrack.title + " ».";
    els.playerClose.disabled = false;
  }

  function renderPlaylists(snapshot) {
    clearChildren(els.playlistsBody);
    const plSnap = playlists.getSnapshot();
    els.playlistsCount.textContent = String(plSnap.playlists.length);

    if (!snapshot.connected) {
      els.playlistsBody.appendChild(
        createStateCard(
          "Compte déconnecté",
          "Connectez-vous pour charger vos playlists en lecture seule.",
          "Se connecter",
          () => controller.connect()
        )
      );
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
      return;
    }

    if (plSnap.playlists.length === 0) {
      els.playlistsBody.appendChild(
        createStateCard(
          plSnap.loadingLists ? "Chargement…" : "Mes playlists",
          plSnap.loadingLists
            ? "Récupération de vos playlists en cours…"
            : "Cliquez ci-dessous pour charger vos playlists à la demande.",
          plSnap.loadingLists ? null : "Charger les playlists",
          plSnap.loadingLists ? null : () => playlists.loadPlaylists(null)
        )
      );
      return;
    }

    const list = el("ul", "item-list");
    for (const pl of plSnap.playlists) {
      const li = document.createElement("li");
      const btn = el("button", "playlist-btn");
      btn.type = "button";
      const isSelected =
        uiState.catalogSource === "playlist" && plSnap.activePlaylistRef === pl.playlistRef;
      btn.setAttribute("aria-current", isSelected ? "true" : "false");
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
      const moreBtn = el("button", "btn btn-secondary btn-sm", "Charger plus de playlists");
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
  }

  function addToQueue(track) {
    queue.add({
      trackRef: track.trackRef,
      title: track.title,
      channel: track.channel,
      availability: track.availability === "unavailable" ? "unavailable" : "candidate",
    });
    renderQueue();
    els.liveStatus.textContent = "Ajouté à la file de séance : " + track.title + ".";
  }

  function renderCatalog(snapshot) {
    clearChildren(els.catalogBody);
    const plSnap = playlists.getSnapshot();
    const isPlaylist = uiState.catalogSource === "playlist";
    const items = isPlaylist ? plSnap.tracks : snapshot.searchResults;
    const nextCursor = isPlaylist ? plSnap.tracksNext : snapshot.searchNext;
    const errorMessage = isPlaylist ? plSnap.errorMessage : snapshot.errorMessage;
    const errorCode = isPlaylist ? plSnap.errorCode : snapshot.errorCode;
    const isBusy = isPlaylist ? plSnap.loadingTracks : snapshot.busy;

    els.catalogHeading.textContent = isPlaylist
      ? plSnap.activePlaylistTitle
        ? "Playlist : " + plSnap.activePlaylistTitle
        : "Playlist"
      : snapshot.lastQuery
        ? "Résultats pour « " + snapshot.lastQuery + " »"
        : "Résultats de recherche";

    if (errorMessage) {
      els.catalogCount.textContent = "0";
      els.catalogBody.appendChild(
        createErrorCard(
          "Action impossible",
          errorMessage,
          errorCode === "signed_out" ? "Se connecter" : "Réessayer",
          () => {
            if (errorCode === "signed_out") {
              controller.connect();
            } else if (isPlaylist && plSnap.activePlaylistRef) {
              playlists.openPlaylist(plSnap.activePlaylistRef, null);
            } else if (snapshot.lastQuery) {
              controller.search(snapshot.lastQuery);
            }
          }
        )
      );
      return;
    }

    if (isBusy && items.length === 0) {
      els.catalogCount.textContent = "…";
      els.catalogBody.appendChild(
        createStateCard("Chargement en cours", "Récupération des pistes…", null, null)
      );
      return;
    }

    if (items.length === 0) {
      els.catalogCount.textContent = "0";
      els.catalogBody.appendChild(
        createStateCard(
          isPlaylist
            ? "Playlist vide"
            : snapshot.lastQuery
              ? "Aucun résultat"
              : "Recherche manuelle",
          isPlaylist
            ? "Aucun titre retourné pour cette playlist."
            : snapshot.lastQuery
              ? "Aucun titre retourné pour cette requête."
              : "Saisissez un morceau ou un artiste puis validez avec Rechercher.",
          null,
          null
        )
      );
      return;
    }

    els.catalogCount.textContent = String(items.length);

    if (isPlaylist && items.length > 0) {
      const prepBtn = el("button", "btn btn-secondary btn-sm", "Préparer la file");
      prepBtn.type = "button";
      prepBtn.addEventListener("click", () => {
        const res = playlists.prepareQueueFromPlaylist({ replace: false });
        const suffix =
          res.unavailableCount > 0
            ? " (" + res.unavailableCount + " indisponible(s) signalée(s))"
            : "";
        els.liveStatus.textContent =
          res.added + " titre(s) ajouté(s) à la file de séance" + suffix + ".";
        renderQueue();
      });
      els.catalogBody.appendChild(prepBtn);
    }

    const list = el("ul", "item-list");

    for (const track of items) {
      const li = el("li", "track-row");
      const isUnavailable = track.availability === "unavailable";
      const isActive =
        snapshot.selectedTrack && snapshot.selectedTrack.trackRef === track.trackRef;
      li.setAttribute("data-active", isActive ? "true" : "false");
      li.setAttribute("data-unavailable", isUnavailable ? "true" : "false");

      const info = el("div", "track-info");
      info.appendChild(el("p", "track-title", track.title));
      const subText = isUnavailable ? track.channel + " · Indisponible" : track.channel;
      info.appendChild(el("p", "track-sub", subText));
      li.appendChild(info);

      const actions = el("div", "track-actions");
      const selectBtn = el("button", "btn btn-sm", isActive ? "Préparé" : "Sélectionner");
      selectBtn.type = "button";
      selectBtn.disabled = isUnavailable;
      selectBtn.addEventListener("click", () => controller.selectTrack(track));
      actions.appendChild(selectBtn);

      const queueBtn = el("button", "btn btn-ghost btn-sm", "+ File");
      queueBtn.type = "button";
      queueBtn.addEventListener("click", () => addToQueue(track));
      actions.appendChild(queueBtn);

      li.appendChild(actions);
      list.appendChild(li);
    }

    els.catalogBody.appendChild(list);

    if (nextCursor) {
      const moreBtn = el("button", "btn btn-secondary btn-sm", "Charger la suite");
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
    uiState.pendingFocusKey = fallback ? fallback.entryId + ":remove" : null;
    renderQueue();
  }

  async function handleManualNext() {
    const candidate = playlists.peekNextCandidate();
    if (!candidate) {
      els.liveStatus.textContent = "Aucun titre lisible suivant dans la file de séance.";
      return;
    }
    const res = await controller.selectTrack(candidate.track);
    if (res && res.ok) {
      playlists.markEntryCurrent(candidate.entryId);
    }
    renderQueue();
  }

  function renderQueue() {
    clearChildren(els.queueBody);
    const qSnap = queue.snapshot();
    const plSnap = playlists.getSnapshot();
    els.queueCount.textContent = String(qSnap.entries.length);

    if (qSnap.entries.length === 0) {
      els.queueBody.appendChild(
        createStateCard(
          "File de séance vide",
          "Ajoutez des titres depuis les résultats ou une playlist pour préparer votre séance.",
          null,
          null
        )
      );
      return;
    }

    const nextBtn = el("button", "btn btn-secondary btn-sm", "Suivant manuel");
    nextBtn.type = "button";
    nextBtn.disabled = playlists.peekNextCandidate() === null;
    nextBtn.addEventListener("click", handleManualNext);
    els.queueBody.appendChild(nextBtn);

    const list = el("ol", "item-list");
    let focusTarget = null;

    qSnap.entries.forEach((entry, index) => {
      const track = entry.track;
      const isUnavailable = track.availability === "unavailable";
      const isCurrent = plSnap.currentEntryId === entry.entryId;
      const li = el("li", "queue-row");
      li.setAttribute("data-unavailable", isUnavailable ? "true" : "false");
      li.setAttribute("data-current", isCurrent ? "true" : "false");

      const top = el("div", "queue-row-top");
      top.appendChild(el("span", "queue-index", String(index + 1)));

      const info = el("div", "track-info");
      info.appendChild(el("p", "track-title", track.title));
      const subText = isUnavailable ? track.channel + " · Indisponible" : track.channel;
      info.appendChild(el("p", "track-sub", subText));
      top.appendChild(info);
      li.appendChild(top);

      const controls = el("div", "queue-controls");

      const upBtn = el("button", "icon-btn", "Monter");
      upBtn.type = "button";
      upBtn.disabled = index === 0;
      upBtn.addEventListener("click", () => moveQueueItem(entry.entryId, -1));
      if (uiState.pendingFocusKey === entry.entryId + ":up" && !upBtn.disabled) {
        focusTarget = upBtn;
      }
      controls.appendChild(upBtn);

      const downBtn = el("button", "icon-btn", "Descendre");
      downBtn.type = "button";
      downBtn.disabled = index === qSnap.entries.length - 1;
      downBtn.addEventListener("click", () => moveQueueItem(entry.entryId, 1));
      if (uiState.pendingFocusKey === entry.entryId + ":down" && !downBtn.disabled) {
        focusTarget = downBtn;
      }
      controls.appendChild(downBtn);

      const removeBtn = el("button", "icon-btn", "Retirer");
      removeBtn.type = "button";
      removeBtn.addEventListener("click", () => removeQueueItem(entry.entryId));
      if (!focusTarget && uiState.pendingFocusKey === entry.entryId + ":remove") {
        focusTarget = removeBtn;
      }
      controls.appendChild(removeBtn);

      li.appendChild(controls);
      list.appendChild(li);
    });

    els.queueBody.appendChild(list);
    uiState.pendingFocusKey = null;
    if (focusTarget) {
      focusTarget.focus();
    }
  }

  function renderAll(snapshot) {
    els.liveStatus.textContent = snapshot.notice;
    renderAccount(snapshot);
    renderPlayerSlot(snapshot);
    renderPlaylists(snapshot);
    renderCatalog(snapshot);
    renderQueue();
  }

  els.searchForm.addEventListener("submit", (event) => {
    event.preventDefault();
    uiState.catalogSource = "search";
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

  els.queueToggle.addEventListener("click", () => {
    uiState.queueCollapsed = !uiState.queueCollapsed;
    uiState.userToggledQueue = true;
    syncQueueLayout();
  });

  for (const btn of els.stateButtons) {
    btn.disabled = true;
  }

  window.addEventListener("resize", () => {
    const shouldCollapse = window.innerWidth <= COMPACT_BREAKPOINT;
    if (shouldCollapse && !uiState.queueCollapsed && !uiState.userToggledQueue) {
      uiState.queueCollapsed = true;
      syncQueueLayout();
    } else if (!shouldCollapse && uiState.queueCollapsed && !uiState.userToggledQueue) {
      uiState.queueCollapsed = false;
      syncQueueLayout();
    }
  });

  syncQueueLayout();
  renderQueue();
  renderAll(controller.getSnapshot());
}

if (typeof document !== "undefined" && document.getElementById("studio-main")) {
  mountStudioUi();
}

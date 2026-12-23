"use strict";

/* RMusic Studio — Interface de démonstration locale (données fictives uniquement) */
(() => {
  const COMPACT_BREAKPOINT = 1024;
  const MAX_QUERY_LENGTH = 200;

  // Données entièrement fictives (aucun identifiant vidéo réel).
  const MOCK_PLAYLISTS = [
    {
      playlistRef: "mock-pl-001",
      title: "Studio nocturne",
      visibility: "Privée",
      tracks: [
        {
          trackRef: "mock-trk-101",
          title: "Nocturne du port",
          channel: "Camille Laurent",
          duration: "3:42",
          availability: "candidate"
        },
        {
          trackRef: "mock-trk-102",
          title: "Signal analogique",
          channel: "Atelier Boréal",
          duration: "4:15",
          availability: "candidate"
        },
        {
          trackRef: "mock-trk-103",
          title: "Pluie sur verre (version maquette)",
          channel: "Méridien Nord",
          duration: "2:58",
          availability: "unavailable"
        }
      ]
    },
    {
      playlistRef: "mock-pl-002",
      title: "Concentration — Matin",
      visibility: "Privée",
      tracks: [
        {
          trackRef: "mock-trk-201",
          title: "Cadence claire",
          channel: "Ensemble Ardoise",
          duration: "5:04",
          availability: "candidate"
        },
        {
          trackRef: "mock-trk-202",
          title: "Brouillard d’octobre",
          channel: "Lucie Moreau",
          duration: "3:36",
          availability: "candidate"
        }
      ]
    },
    {
      playlistRef: "mock-pl-003",
      title: "Séance acoustique",
      visibility: "Publique",
      tracks: [
        {
          trackRef: "mock-trk-301",
          title: "Corde à vide",
          channel: "Julien Delacroix",
          duration: "4:08",
          availability: "candidate"
        },
        {
          trackRef: "mock-trk-302",
          title: "Matin sur l’eau",
          channel: "Camille Laurent",
          duration: "3:51",
          availability: "candidate"
        }
      ]
    }
  ];

  const MOCK_SEARCH_CATALOG = [
    {
      trackRef: "mock-trk-101",
      title: "Nocturne du port",
      channel: "Camille Laurent",
      duration: "3:42",
      availability: "candidate"
    },
    {
      trackRef: "mock-trk-102",
      title: "Signal analogique",
      channel: "Atelier Boréal",
      duration: "4:15",
      availability: "candidate"
    },
    {
      trackRef: "mock-trk-201",
      title: "Cadence claire",
      channel: "Ensemble Ardoise",
      duration: "5:04",
      availability: "candidate"
    },
    {
      trackRef: "mock-trk-202",
      title: "Brouillard d’octobre",
      channel: "Lucie Moreau",
      duration: "3:36",
      availability: "candidate"
    },
    {
      trackRef: "mock-trk-301",
      title: "Corde à vide",
      channel: "Julien Delacroix",
      duration: "4:08",
      availability: "candidate"
    },
    {
      trackRef: "mock-trk-303",
      title: "Horizon de craie",
      channel: "Studio Lisière",
      duration: "3:29",
      availability: "candidate"
    },
    {
      trackRef: "mock-trk-103",
      title: "Pluie sur verre (version maquette)",
      channel: "Méridien Nord",
      duration: "2:58",
      availability: "unavailable"
    }
  ];

  const INITIAL_QUEUE = [
    {
      queueId: "q-1",
      trackRef: "mock-trk-101",
      title: "Nocturne du port",
      channel: "Camille Laurent",
      duration: "3:42",
      note: "Ouverture douce"
    },
    {
      queueId: "q-2",
      trackRef: "mock-trk-201",
      title: "Cadence claire",
      channel: "Ensemble Ardoise",
      duration: "5:04",
      note: ""
    },
    {
      queueId: "q-3",
      trackRef: "mock-trk-101",
      title: "Nocturne du port",
      channel: "Camille Laurent",
      duration: "3:42",
      note: "Rappel (doublon conservé)"
    }
  ];

  const state = {
    viewMode: "normal", // "normal" | "empty" | "error"
    connected: true,
    selectedPlaylistRef: "mock-pl-001",
    catalogSource: "search", // "search" | "playlist"
    lastQuery: "",
    searchResults: MOCK_SEARCH_CATALOG.slice(),
    selectedTrack: null,
    queue: INITIAL_QUEUE.map((item) => ({ ...item })),
    queueSeq: 4,
    queueCollapsed: window.innerWidth <= COMPACT_BREAKPOINT,
    userToggledQueue: false
  };

  const els = {
    main: document.getElementById("studio-main"),
    searchForm: document.getElementById("search-form"),
    searchInput: document.getElementById("search-input"),
    accountBadge: document.getElementById("account-badge"),
    accountToggle: document.getElementById("account-toggle"),
    stateButtons: Array.from(document.querySelectorAll("[data-state-btn]")),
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
    queueBody: document.getElementById("queue-body")
  };

  function announce(message) {
    els.liveStatus.textContent = message;
  }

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
    els.main.setAttribute("data-queue-collapsed", state.queueCollapsed ? "true" : "false");
    els.queueToggle.setAttribute("aria-expanded", state.queueCollapsed ? "false" : "true");
    els.queueToggle.textContent = state.queueCollapsed ? "Afficher la file" : "Replier la file";
  }

  function renderAccount() {
    els.accountBadge.setAttribute("data-connected", state.connected ? "true" : "false");
    els.accountBadge.textContent = state.connected ? "Connecté (simulé)" : "Déconnecté";
    els.accountToggle.setAttribute("aria-pressed", state.connected ? "true" : "false");
    els.accountToggle.textContent = state.connected ? "Se déconnecter" : "Se connecter";
  }

  function renderStateButtons() {
    for (const btn of els.stateButtons) {
      const isCurrent = btn.getAttribute("data-state-btn") === state.viewMode;
      btn.setAttribute("aria-pressed", isCurrent ? "true" : "false");
    }
  }

  function renderPlayerSlot() {
    if (!state.selectedTrack) {
      els.playerSlot.setAttribute("data-has-track", "false");
      els.playerSlotEyebrow.textContent = "En attente de sélection";
      els.playerSlotTitle.textContent = "Aucun titre sélectionné";
      els.playerSlotChannel.textContent =
        "Choisissez un titre dans les résultats ou une playlist pour préparer cette zone.";
      els.playerMetaNote.textContent =
        "Contrôles et attribution officiels préservés ici, sans superposition.";
      els.playerClose.disabled = true;
      return;
    }

    els.playerSlot.setAttribute("data-has-track", "true");
    els.playerSlotEyebrow.textContent = "Sélection simulée · Lecteur officiel";
    els.playerSlotTitle.textContent = state.selectedTrack.title;
    els.playerSlotChannel.textContent =
      state.selectedTrack.channel + " · " + state.selectedTrack.duration + " · Réf. fictive";
    els.playerMetaNote.textContent =
      "Zone réservée active pour « " + state.selectedTrack.title + " » (lecture non lancée en maquette).";
    els.playerClose.disabled = false;
  }

  function renderPlaylists() {
    clearChildren(els.playlistsBody);

    if (state.viewMode === "error") {
      els.playlistsCount.textContent = "0";
      els.playlistsBody.appendChild(
        createErrorCard(
          "Impossible de charger les playlists",
          "Erreur simulée (quota atteint ou réseau indisponible). Aucune donnée réelle sollicitée.",
          "Revenir à l’état normal",
          () => setViewMode("normal")
        )
      );
      return;
    }

    if (!state.connected) {
      els.playlistsCount.textContent = "0";
      els.playlistsBody.appendChild(
        createStateCard(
          "Compte déconnecté",
          "Connectez-vous (état simulé) pour afficher vos playlists en lecture seule.",
          "Se connecter (simulé)",
          toggleConnection
        )
      );
      return;
    }

    if (state.viewMode === "empty") {
      els.playlistsCount.textContent = "0";
      els.playlistsBody.appendChild(
        createStateCard(
          "Aucune playlist",
          "Votre compte simulé ne contient aucune playlist pour le moment.",
          null,
          null
        )
      );
      return;
    }

    els.playlistsCount.textContent = String(MOCK_PLAYLISTS.length);
    const list = el("ul", "item-list");

    for (const pl of MOCK_PLAYLISTS) {
      const li = document.createElement("li");
      const btn = el("button", "playlist-btn");
      btn.type = "button";
      const isSelected = state.catalogSource === "playlist" && state.selectedPlaylistRef === pl.playlistRef;
      btn.setAttribute("aria-current", isSelected ? "true" : "false");

      btn.appendChild(el("span", "playlist-title", pl.title));
      btn.appendChild(
        el("span", "playlist-meta", pl.visibility + " · " + pl.tracks.length + " titres")
      );

      btn.addEventListener("click", () => {
        state.selectedPlaylistRef = pl.playlistRef;
        state.catalogSource = "playlist";
        announce("Playlist affichée : " + pl.title + ".");
        renderPlaylists();
        renderCatalog();
      });

      li.appendChild(btn);
      list.appendChild(li);
    }

    els.playlistsBody.appendChild(list);
    els.playlistsBody.appendChild(
      el(
        "p",
        "session-hint",
        "Lecture seule en mémoire. Pour révoquer un accès réel, utilisez les paramètres de votre compte Google."
      )
    );
  }

  function getActiveCatalogTracks() {
    if (state.catalogSource === "playlist") {
      const found = MOCK_PLAYLISTS.find((pl) => pl.playlistRef === state.selectedPlaylistRef);
      return {
        heading: found ? "Playlist : " + found.title : "Playlist",
        tracks: found ? found.tracks : []
      };
    }

    const heading = state.lastQuery
      ? "Résultats pour « " + state.lastQuery + " »"
      : "Résultats simulés";
    return {
      heading,
      tracks: state.searchResults
    };
  }

  function selectTrack(track) {
    if (track.availability === "unavailable") {
      announce("Titre indisponible dans cette maquette : " + track.title + ".");
      return;
    }
    state.selectedTrack = track;
    renderPlayerSlot();
    renderCatalog();
    announce("Titre préparé dans la zone lecteur : " + track.title + ".");
  }

  function addToQueue(track) {
    state.queue.push({
      queueId: "q-" + state.queueSeq++,
      trackRef: track.trackRef,
      title: track.title,
      channel: track.channel,
      duration: track.duration,
      note: ""
    });
    renderQueue();
    announce("Ajouté à la file de séance : " + track.title + ".");
  }

  function renderCatalog() {
    clearChildren(els.catalogBody);

    if (state.viewMode === "error") {
      els.catalogHeading.textContent = "Erreur de chargement";
      els.catalogCount.textContent = "0";
      els.catalogBody.appendChild(
        createErrorCard(
          "Service indisponible (erreur simulée)",
          "La recherche n’a pas pu aboutir. Vérifiez votre connexion ou réessayez ultérieurement.",
          "Réessayer",
          () => setViewMode("normal")
        )
      );
      return;
    }

    const active = getActiveCatalogTracks();
    els.catalogHeading.textContent = active.heading;

    if (state.viewMode === "empty" || active.tracks.length === 0) {
      els.catalogCount.textContent = "0";
      els.catalogBody.appendChild(
        createStateCard(
          "Aucun résultat",
          state.lastQuery
            ? "Aucun titre fictif ne correspond à cette recherche."
            : "Saisissez un mot-clé puis validez avec le bouton Rechercher.",
          state.lastQuery ? "Afficher tout le catalogue" : null,
          state.lastQuery
            ? () => {
                state.lastQuery = "";
                state.catalogSource = "search";
                state.searchResults = MOCK_SEARCH_CATALOG.slice();
                els.searchInput.value = "";
                renderCatalog();
                renderPlaylists();
              }
            : null
        )
      );
      return;
    }

    els.catalogCount.textContent = String(active.tracks.length);
    const list = el("ul", "item-list");

    for (const track of active.tracks) {
      const li = el("li", "track-row");
      const isUnavailable = track.availability === "unavailable";
      const isActive = state.selectedTrack && state.selectedTrack.trackRef === track.trackRef;
      li.setAttribute("data-active", isActive ? "true" : "false");
      li.setAttribute("data-unavailable", isUnavailable ? "true" : "false");

      const info = el("div", "track-info");
      info.appendChild(el("p", "track-title", track.title));
      const metaText = isUnavailable
        ? track.channel + " · " + track.duration + " · Indisponible"
        : track.channel + " · " + track.duration;
      info.appendChild(el("p", "track-sub", metaText));
      li.appendChild(info);

      const actions = el("div", "track-actions");

      const selectBtn = el("button", "btn btn-sm", isActive ? "Préparé" : "Sélectionner");
      selectBtn.type = "button";
      selectBtn.disabled = isUnavailable;
      selectBtn.setAttribute(
        "aria-label",
        (isUnavailable ? "Indisponible : " : "Sélectionner ") + track.title
      );
      selectBtn.addEventListener("click", () => selectTrack(track));
      actions.appendChild(selectBtn);

      const queueBtn = el("button", "btn btn-ghost btn-sm", "+ File");
      queueBtn.type = "button";
      queueBtn.disabled = isUnavailable;
      queueBtn.setAttribute("aria-label", "Ajouter " + track.title + " à la file de séance");
      queueBtn.addEventListener("click", () => addToQueue(track));
      actions.appendChild(queueBtn);

      li.appendChild(actions);
      list.appendChild(li);
    }

    els.catalogBody.appendChild(list);
  }

  function moveQueueItem(index, delta) {
    const target = index + delta;
    if (target < 0 || target >= state.queue.length) {
      return;
    }
    const copy = state.queue.slice();
    const moved = copy.splice(index, 1)[0];
    copy.splice(target, 0, moved);
    state.queue = copy;
    renderQueue();
    announce("Position modifiée pour " + moved.title + " (position " + (target + 1) + ").");
  }

  function removeQueueItem(index) {
    const removed = state.queue[index];
    state.queue = state.queue.filter((_, idx) => idx !== index);
    renderQueue();
    if (removed) {
      announce("Retiré de la file : " + removed.title + ".");
    }
  }

  function renderQueue() {
    clearChildren(els.queueBody);

    if (state.viewMode === "error") {
      els.queueCount.textContent = "0";
      els.queueBody.appendChild(
        createErrorCard(
          "File temporairement indisponible",
          "L’affichage de la file est suspendu en état d’erreur simulé.",
          null,
          null
        )
      );
      return;
    }

    if (state.viewMode === "empty" || state.queue.length === 0) {
      els.queueCount.textContent = "0";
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

    els.queueCount.textContent = String(state.queue.length);
    els.queueBody.appendChild(
      el("p", "queue-group-hint", "Ordre manuel temporaire. La playlist d’origine reste intacte.")
    );

    const list = el("ol", "item-list");
    state.queue.forEach((item, index) => {
      const li = el("li", "queue-row");

      const top = el("div", "queue-row-top");
      top.appendChild(el("span", "queue-index", String(index + 1)));

      const info = el("div", "track-info");
      info.appendChild(el("p", "track-title", item.title));
      info.appendChild(el("p", "track-sub", item.channel + " · " + item.duration));
      top.appendChild(info);
      li.appendChild(top);

      if (item.note) {
        li.appendChild(el("p", "queue-note", "Note : " + item.note));
      }

      const controls = el("div", "queue-controls");

      const upBtn = el("button", "icon-btn", "Monter");
      upBtn.type = "button";
      upBtn.disabled = index === 0;
      upBtn.setAttribute("aria-label", "Monter " + item.title + " dans la file");
      upBtn.addEventListener("click", () => moveQueueItem(index, -1));
      controls.appendChild(upBtn);

      const downBtn = el("button", "icon-btn", "Descendre");
      downBtn.type = "button";
      downBtn.disabled = index === state.queue.length - 1;
      downBtn.setAttribute("aria-label", "Descendre " + item.title + " dans la file");
      downBtn.addEventListener("click", () => moveQueueItem(index, 1));
      controls.appendChild(downBtn);

      const removeBtn = el("button", "icon-btn", "Retirer");
      removeBtn.type = "button";
      removeBtn.setAttribute("aria-label", "Retirer " + item.title + " de la file");
      removeBtn.addEventListener("click", () => removeQueueItem(index));
      controls.appendChild(removeBtn);

      li.appendChild(controls);
      list.appendChild(li);
    });

    els.queueBody.appendChild(list);
  }

  function setViewMode(mode) {
    state.viewMode = mode;
    renderStateButtons();
    renderPlaylists();
    renderCatalog();
    renderQueue();
    if (mode === "normal") {
      announce("État normal simulé.");
    } else if (mode === "empty") {
      announce("État vide simulé.");
    } else {
      announce("État d’erreur simulé.");
    }
  }

  function toggleConnection() {
    state.connected = !state.connected;
    if (!state.connected) {
      state.selectedTrack = null;
      if (state.catalogSource === "playlist") {
        state.catalogSource = "search";
      }
      announce("Session simulée fermée. Zone lecteur et playlists purgées.");
    } else {
      announce("Connexion simulée établie (aucun OAuth réel).");
    }
    renderAccount();
    renderPlayerSlot();
    renderPlaylists();
    renderCatalog();
  }

  function handleSearchSubmit(event) {
    event.preventDefault();
    const raw = els.searchInput.value.trim();

    if (raw.length === 0) {
      state.lastQuery = "";
      state.catalogSource = "search";
      state.searchResults = MOCK_SEARCH_CATALOG.slice();
      announce("Saisissez un terme de recherche ou parcourez le catalogue simulé.");
      renderPlaylists();
      renderCatalog();
      return;
    }

    if (raw.length > MAX_QUERY_LENGTH) {
      announce("Requête trop longue (200 caractères maximum).");
      return;
    }

    const needle = raw.toLowerCase();
    state.lastQuery = raw;
    state.catalogSource = "search";
    state.searchResults = MOCK_SEARCH_CATALOG.filter(
      (track) =>
        track.title.toLowerCase().includes(needle) ||
        track.channel.toLowerCase().includes(needle)
    );

    if (state.viewMode !== "normal") {
      state.viewMode = "normal";
      renderStateButtons();
    }

    announce(
      state.searchResults.length + " résultat(s) simulé(s) pour « " + raw + " »."
    );
    renderPlaylists();
    renderCatalog();
    renderQueue();
  }

  function bindEvents() {
    els.searchForm.addEventListener("submit", handleSearchSubmit);
    els.accountToggle.addEventListener("click", toggleConnection);

    els.playerClose.addEventListener("click", () => {
      state.selectedTrack = null;
      renderPlayerSlot();
      renderCatalog();
      announce("Zone lecteur libérée.");
    });

    els.queueToggle.addEventListener("click", () => {
      state.queueCollapsed = !state.queueCollapsed;
      state.userToggledQueue = true;
      syncQueueLayout();
      announce(state.queueCollapsed ? "File de séance repliée." : "File de séance affichée.");
    });

    for (const btn of els.stateButtons) {
      btn.addEventListener("click", () => {
        const nextMode = btn.getAttribute("data-state-btn");
        if (nextMode === "normal" || nextMode === "empty" || nextMode === "error") {
          setViewMode(nextMode);
        }
      });
    }

    window.addEventListener("resize", () => {
      const shouldCollapse = window.innerWidth <= COMPACT_BREAKPOINT;
      if (shouldCollapse && !state.queueCollapsed && !state.userToggledQueue) {
        state.queueCollapsed = true;
        syncQueueLayout();
      } else if (!shouldCollapse && state.queueCollapsed && !state.userToggledQueue) {
        state.queueCollapsed = false;
        syncQueueLayout();
      }
    });
  }

  function init() {
    bindEvents();
    syncQueueLayout();
    renderAccount();
    renderStateButtons();
    renderPlayerSlot();
    renderPlaylists();
    renderCatalog();
    renderQueue();
  }

  init();
})();

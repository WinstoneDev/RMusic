/* RMusic Studio — Bibliothèque personnelle (Favoris, Mes playlists, page playlist, Historique). */
import {
  clearChildren,
  createStateCard,
  createThumb,
  el,
  formatIndex,
  formatRelativeDate,
} from "./dom.js";
import { stripTrailingTopic } from "./artist_credits.js";

function matchesFilter(entry, filterTerm) {
  if (!filterTerm) return true;
  const hay = [entry.title, entry.artist, entry.channel, entry.album]
    .filter(Boolean)
    .join(" ")
    .toLowerCase();
  return hay.includes(filterTerm);
}

function sortTracks(tracks, sortMode) {
  if (sortMode === "title") {
    return [...tracks].sort((a, b) => (a.title || "").localeCompare(b.title || "", "fr"));
  }
  if (sortMode === "artist") {
    return [...tracks].sort((a, b) =>
      (a.artist || a.channel || "").localeCompare(b.artist || b.channel || "", "fr")
    );
  }
  return tracks;
}

function createPlaylistCover(playlist) {
  const firstThumb = (playlist.tracks || []).find((t) => t && t.thumbnail);
  if (firstThumb) {
    const thumb = createThumb(firstThumb.thumbnail, "playlist-hero-cover");
    if (thumb) return thumb;
  }
  const placeholder = el("span", "playlist-hero-cover playlist-hero-placeholder", "♫");
  placeholder.setAttribute("aria-hidden", "true");
  return placeholder;
}

export function renderLibraryView({
  els,
  state,
  libraryStore,
  personalPlaylists,
  onSyncNav,
  onNotice,
  onPlayTrack,
  onPlayAll,
  onPlayNext,
  onOpenArtist,
  onRenderQueue,
  createAddToPlaylistControl,
  bindTrackContextMenu,
  rerender,
}) {
  onSyncNav();
  clearChildren(els.catalogBody);

  const isFavTab = state.historyTab === "favorites";
  const isPlaylistsTab = state.historyTab === "playlists";
  const recent = libraryStore.getRecent();
  const favs = libraryStore.getFavorites();
  const personalLists = personalPlaylists.list();
  const rawItems = isFavTab ? favs : recent;
  const filterTerm = (state.libraryFilter || "").trim().toLowerCase();

  if (els.catalogQueueAll) {
    els.catalogQueueAll.hidden = true;
  }

  // Page dédiée d'une playlist personnelle
  if (isPlaylistsTab && state.activePersonalPlaylistId) {
    const activePl = personalPlaylists.get(state.activePersonalPlaylistId);
    if (!activePl) {
      state.activePersonalPlaylistId = null;
    } else {
      els.catalogHeading.textContent = activePl.name;
      els.catalogCount.textContent = String(activePl.tracks.length);

      const hero = el("section", "playlist-hero");
      hero.appendChild(createPlaylistCover(activePl));
      const heroCopy = el("div", "playlist-hero-copy");
      heroCopy.appendChild(el("span", "kicker", "Playlist personnelle"));
      heroCopy.appendChild(el("h3", "playlist-hero-title", activePl.name));
      heroCopy.appendChild(
        el(
          "p",
          "playlist-hero-sub",
          activePl.tracks.length + (activePl.tracks.length <= 1 ? " titre" : " titres")
        )
      );

      const heroActions = el("div", "playlist-hero-actions");
      const backBtn = el("button", "home-section-link", "← Mes playlists");
      backBtn.type = "button";
      backBtn.addEventListener("click", () => {
        state.activePersonalPlaylistId = null;
        state.playlistFilter = "";
        state.playlistSort = "order";
        rerender();
      });

      if (activePl.tracks.length > 0) {
        const playAllBtn = el("button", "welcome-action hero-pill-btn", "Tout lire");
        playAllBtn.type = "button";
        playAllBtn.addEventListener("click", () => onPlayAll(activePl.tracks, activePl.name, false));
        heroActions.appendChild(playAllBtn);

        const shuffleBtn = el("button", "btn-header-action", "Aléatoire");
        shuffleBtn.type = "button";
        shuffleBtn.addEventListener("click", () => onPlayAll(activePl.tracks, activePl.name, true));
        heroActions.appendChild(shuffleBtn);
      }
      heroActions.appendChild(backBtn);
      heroCopy.appendChild(heroActions);
      hero.appendChild(heroCopy);
      els.catalogBody.appendChild(hero);

      if (activePl.tracks.length > 0) {
        const toolbar = el("div", "library-tabs-bar playlist-toolbar");
        const filterInput = document.createElement("input");
        filterInput.type = "search";
        filterInput.className = "playlist-create-input";
        filterInput.maxLength = 80;
        filterInput.value = state.playlistFilter || "";
        filterInput.placeholder = "Filtrer cette playlist…";
        filterInput.setAttribute("aria-label", "Filtrer cette playlist");
        filterInput.addEventListener("input", () => {
          const cursor = filterInput.selectionStart;
          state.playlistFilter = filterInput.value;
          rerender();
          const next = els.catalogBody.querySelector(".playlist-toolbar .playlist-create-input");
          if (next) {
            next.focus();
            if (typeof cursor === "number") next.setSelectionRange(cursor, cursor);
          }
        });
        toolbar.appendChild(filterInput);

        const sortSelect = document.createElement("select");
        sortSelect.className = "playlist-sort-select";
        sortSelect.setAttribute("aria-label", "Trier la playlist");
        for (const [val, label] of [
          ["order", "Ordre d’ajout"],
          ["title", "Titre A–Z"],
          ["artist", "Artiste A–Z"],
        ]) {
          const opt = document.createElement("option");
          opt.value = val;
          opt.textContent = label;
          opt.selected = (state.playlistSort || "order") === val;
          sortSelect.appendChild(opt);
        }
        sortSelect.addEventListener("change", () => {
          state.playlistSort = sortSelect.value;
          rerender();
        });
        toolbar.appendChild(sortSelect);
        els.catalogBody.appendChild(toolbar);
      }

      const plFilter = (state.playlistFilter || "").trim().toLowerCase();
      const displayedTracks = sortTracks(
        activePl.tracks.filter((entry) => matchesFilter(entry, plFilter)),
        state.playlistSort || "order"
      );

      if (activePl.tracks.length === 0) {
        els.catalogBody.appendChild(
          createStateCard(
            "Playlist vide",
            "Ajoutez des titres depuis la recherche, l’historique ou vos favoris via le menu contextuel.",
            null,
            null
          )
        );
        return;
      }

      if (displayedTracks.length === 0) {
        els.catalogBody.appendChild(
          createStateCard("Aucun résultat", "Aucun titre ne correspond à ce filtre.", null, null)
        );
        return;
      }

      const list = el("ul", "catalog-list");
      displayedTracks.forEach((entry, index) => {
        const li = el("li", "track-row");
        const mainBtn = el("button", "track-main");
        mainBtn.type = "button";
        mainBtn.appendChild(el("span", "track-index", formatIndex(index)));
        const thumb = createThumb(entry.thumbnail, "thumb-track");
        if (thumb) mainBtn.appendChild(thumb);
        const meta = el("span", "track-meta");
        meta.appendChild(el("span", "track-title", entry.title || "Titre"));
        const sub = [stripTrailingTopic(entry.artist || entry.channel || "Artiste inconnu"), entry.album]
          .filter(Boolean)
          .join(" · ");
        meta.appendChild(el("span", "track-sub", sub));
        mainBtn.appendChild(meta);
        mainBtn.addEventListener("click", () => onPlayTrack(entry, activePl.name));
        li.appendChild(mainBtn);

        const playNextBtn = el("button", "track-queue-btn", "↳");
        playNextBtn.type = "button";
        playNextBtn.title = "Lire ensuite";
        playNextBtn.setAttribute("aria-label", "Lire ensuite : " + (entry.title || "Titre"));
        playNextBtn.addEventListener("click", () => {
          onPlayNext(entry);
          onRenderQueue();
        });
        li.appendChild(playNextBtn);

        const removeBtn = el("button", "track-queue-btn", "×");
        removeBtn.type = "button";
        removeBtn.title = "Retirer de la playlist";
        removeBtn.setAttribute("aria-label", "Retirer de la playlist : " + (entry.title || "Titre"));
        removeBtn.addEventListener("click", () => {
          personalPlaylists.removeTrack(activePl.id, entry);
          onNotice("Retiré de « " + activePl.name + " ».");
          rerender();
        });
        li.appendChild(removeBtn);

        if (typeof bindTrackContextMenu === "function") {
          bindTrackContextMenu(li, entry, { originLabel: activePl.name });
        }
        list.appendChild(li);
      });
      els.catalogBody.appendChild(list);
      return;
    }
  }

  // En-tête de collection (Historique / Favoris / Mes playlists)
  els.catalogHeading.textContent = isPlaylistsTab
    ? "Mes playlists"
    : isFavTab
      ? "Favoris"
      : "Historique d’écoute";
  const items = !isPlaylistsTab ? rawItems.filter((entry) => matchesFilter(entry, filterTerm)) : [];
  els.catalogCount.textContent = String(isPlaylistsTab ? personalLists.length : items.length);

  const bar = el("div", "library-tabs-bar");
  const tabs = el("div", "library-tabs");
  tabs.setAttribute("role", "tablist");
  tabs.setAttribute("aria-label", "Sections de la bibliothèque");

  for (const [key, label, active] of [
    ["recent", "Historique (" + recent.length + ")", !isFavTab && !isPlaylistsTab],
    ["favorites", "Favoris (" + favs.length + ")", isFavTab],
    ["playlists", "Mes playlists (" + personalLists.length + ")", isPlaylistsTab],
  ]) {
    const tabBtn = el("button", "library-tab", label);
    tabBtn.type = "button";
    tabBtn.setAttribute("role", "tab");
    tabBtn.setAttribute("aria-selected", active ? "true" : "false");
    tabBtn.addEventListener("click", () => {
      state.historyTab = key;
      state.activePersonalPlaylistId = null;
      rerender();
    });
    tabs.appendChild(tabBtn);
  }
  bar.appendChild(tabs);

  if (!isFavTab && !isPlaylistsTab && recent.length > 0) {
    const clearBtn = el("button", "home-section-link", "Vider l’historique");
    clearBtn.type = "button";
    clearBtn.addEventListener("click", () => {
      libraryStore.clearHistory();
      onNotice("Historique d’écoute effacé.");
      rerender();
    });
    bar.appendChild(clearBtn);
  }
  els.catalogBody.appendChild(bar);

  // Onglet Mes playlists
  if (isPlaylistsTab) {
    const createForm = document.createElement("form");
    createForm.className = "playlist-create-form";
    const nameInput = document.createElement("input");
    nameInput.type = "text";
    nameInput.className = "playlist-create-input";
    nameInput.maxLength = 80;
    nameInput.placeholder = "Nom de la nouvelle playlist…";
    nameInput.setAttribute("aria-label", "Nom de la nouvelle playlist RMusic");
    const createBtn = el("button", "btn-header-action", "Créer");
    createBtn.type = "submit";
    createForm.append(nameInput, createBtn);
    createForm.addEventListener("submit", (event) => {
      event.preventDefault();
      const created = personalPlaylists.create(nameInput.value);
      if (created) {
        onNotice("Playlist créée : « " + created.name + " ».");
        nameInput.value = "";
        rerender();
      } else {
        onNotice("Saisissez un nom de playlist valide.");
      }
    });
    bar.appendChild(createForm);

    if (personalLists.length === 0) {
      els.catalogBody.appendChild(
        createStateCard(
          "Aucune playlist personnelle",
          "Créez une playlist ci-dessus pour organiser vos titres dans RMusic.",
          null,
          null
        )
      );
      return;
    }

    const list = el("ul", "catalog-list");
    personalLists.forEach((pl, index) => {
      const li = el("li", "track-row");
      if (state.renamingPersonalPlaylistId === pl.id) {
        const renameForm = document.createElement("form");
        renameForm.className = "playlist-create-form";
        const rInput = document.createElement("input");
        rInput.type = "text";
        rInput.className = "playlist-create-input";
        rInput.maxLength = 80;
        rInput.value = pl.name;
        rInput.setAttribute("aria-label", "Nouveau nom pour " + pl.name);
        const saveBtn = el("button", "btn-header-action", "OK");
        saveBtn.type = "submit";
        const cancelBtn = el("button", "track-queue-btn", "×");
        cancelBtn.type = "button";
        cancelBtn.setAttribute("aria-label", "Annuler le renommage");
        cancelBtn.addEventListener("click", () => {
          state.renamingPersonalPlaylistId = null;
          rerender();
        });
        renameForm.append(rInput, saveBtn, cancelBtn);
        renameForm.addEventListener("submit", (event) => {
          event.preventDefault();
          if (personalPlaylists.rename(pl.id, rInput.value)) {
            state.renamingPersonalPlaylistId = null;
            onNotice("Playlist renommée.");
            rerender();
          }
        });
        li.appendChild(renameForm);
        list.appendChild(li);
        return;
      }

      const mainBtn = el("button", "track-main");
      mainBtn.type = "button";
      mainBtn.appendChild(el("span", "track-index", formatIndex(index)));
      const firstTrack = (pl.tracks || []).find((t) => t && t.thumbnail);
      const thumb = firstTrack ? createThumb(firstTrack.thumbnail, "thumb-track") : null;
      if (thumb) mainBtn.appendChild(thumb);
      const meta = el("span", "track-meta");
      meta.appendChild(el("span", "track-title", pl.name));
      meta.appendChild(
        el("span", "track-sub", pl.tracks.length + (pl.tracks.length <= 1 ? " titre" : " titres"))
      );
      mainBtn.appendChild(meta);
      mainBtn.addEventListener("click", () => {
        state.activePersonalPlaylistId = pl.id;
        state.playlistFilter = "";
        state.playlistSort = "order";
        rerender();
      });
      li.appendChild(mainBtn);

      const renameBtn = el("button", "track-queue-btn", "✎");
      renameBtn.type = "button";
      renameBtn.title = "Renommer";
      renameBtn.setAttribute("aria-label", "Renommer : " + pl.name);
      renameBtn.addEventListener("click", () => {
        state.renamingPersonalPlaylistId = pl.id;
        rerender();
      });
      li.appendChild(renameBtn);

      const delBtn = el("button", "track-queue-btn", "×");
      delBtn.type = "button";
      delBtn.title = "Supprimer";
      delBtn.setAttribute("aria-label", "Supprimer : " + pl.name);
      delBtn.addEventListener("click", () => {
        personalPlaylists.remove(pl.id);
        onNotice("Playlist supprimée : « " + pl.name + " ».");
        rerender();
      });
      li.appendChild(delBtn);
      list.appendChild(li);
    });
    els.catalogBody.appendChild(list);
    return;
  }

  // Onglets Favoris et Historique
  if (rawItems.length > 0) {
    const filterInput = document.createElement("input");
    filterInput.type = "search";
    filterInput.className = "playlist-create-input";
    filterInput.maxLength = 80;
    filterInput.value = state.libraryFilter || "";
    filterInput.placeholder = isFavTab ? "Filtrer les favoris…" : "Filtrer l’historique…";
    filterInput.setAttribute("aria-label", isFavTab ? "Filtrer les favoris" : "Filtrer l’historique");
    filterInput.addEventListener("input", () => {
      const cursor = filterInput.selectionStart;
      state.libraryFilter = filterInput.value;
      rerender();
      const nextInput = els.catalogBody.querySelector(".playlist-create-input");
      if (nextInput) {
        nextInput.focus();
        if (typeof cursor === "number") {
          nextInput.setSelectionRange(cursor, cursor);
        }
      }
    });
    bar.appendChild(filterInput);
  }

  if (items.length === 0) {
    els.catalogBody.appendChild(
      createStateCard(
        filterTerm ? "Aucun résultat" : isFavTab ? "Aucun favori" : "Aucun historique",
        filterTerm
          ? "Aucun titre ne correspond à « " + state.libraryFilter.trim() + " »."
          : isFavTab
            ? "Ajoutez des titres avec le cœur pour les retrouver ici."
            : "Les titres écoutés au moins 30 secondes dans RMusic apparaîtront ici.",
        null,
        null
      )
    );
    return;
  }

  const list = el("ul", "catalog-list");
  items.forEach((entry, index) => {
    const li = el("li", "track-row");
    const mainBtn = el("button", "track-main");
    mainBtn.type = "button";
    mainBtn.appendChild(el("span", "track-index", formatIndex(index)));
    const thumb = createThumb(entry.thumbnail, "thumb-track");
    if (thumb) mainBtn.appendChild(thumb);
    const meta = el("span", "track-meta");
    meta.appendChild(el("span", "track-title", entry.title || "Titre"));
    const rawArtistLabel = entry.artist || entry.channel || "Artiste inconnu";
    const artistLabel = stripTrailingTopic(rawArtistLabel) || "Artiste inconnu";
    const dateLabel = formatRelativeDate(isFavTab ? entry.addedAt : entry.playedAt);
    const sub = [artistLabel, entry.album, dateLabel].filter(Boolean).join(" · ");
    meta.appendChild(el("span", "track-sub", sub));
    mainBtn.appendChild(meta);
    mainBtn.addEventListener("click", () => onPlayTrack(entry, isFavTab ? "Favoris" : "Historique"));
    li.appendChild(mainBtn);

    if (artistLabel && artistLabel !== "Artiste inconnu") {
      const artistBtn = el("button", "track-queue-btn", "♪");
      artistBtn.type = "button";
      artistBtn.title = "Fiche artiste : " + artistLabel;
      artistBtn.setAttribute("aria-label", "Voir la fiche artiste : " + artistLabel);
      artistBtn.addEventListener("click", () => onOpenArtist(artistLabel));
      li.appendChild(artistBtn);
    }

    const playNextBtn = el("button", "track-queue-btn", "↳");
    playNextBtn.type = "button";
    playNextBtn.title = "Lire ensuite";
    playNextBtn.setAttribute("aria-label", "Lire ensuite : " + (entry.title || "Titre"));
    playNextBtn.addEventListener("click", () => {
      onPlayNext(entry);
      onRenderQueue();
    });
    li.appendChild(playNextBtn);

    const isFav = libraryStore.isFavorite(entry);
    const favBtn = el("button", "track-queue-btn", isFav ? "♥" : "♡");
    favBtn.type = "button";
    favBtn.title = isFav ? "Retirer des favoris" : "Ajouter aux favoris";
    favBtn.setAttribute("aria-pressed", isFav ? "true" : "false");
    favBtn.setAttribute(
      "aria-label",
      (isFav ? "Retirer des favoris : " : "Ajouter aux favoris : ") + (entry.title || "Titre")
    );
    favBtn.addEventListener("click", () => {
      libraryStore.toggleFavorite(entry);
      rerender();
    });
    li.appendChild(favBtn);

    const addPlSel = createAddToPlaylistControl(entry);
    if (addPlSel) {
      li.appendChild(addPlSel);
    }
    if (typeof bindTrackContextMenu === "function") {
      bindTrackContextMenu(li, entry, {
        originLabel: isFavTab ? "Favoris" : "Historique",
      });
    }
    list.appendChild(li);
  });
  els.catalogBody.appendChild(list);
}

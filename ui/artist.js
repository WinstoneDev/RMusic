/* RMusic Studio — Fiche Artiste (métadonnées vérifiées TheAudioDB + titres de la bibliothèque). */
import { clearChildren, createStateCard, createThumb, el, formatIndex } from "./dom.js";
import { exactArtistMatch, stripTrailingTopic } from "./artist_credits.js";

function collectMatchingLibraryTracks(artistName, { favorites, recent, personalPlaylists }) {
  if (!artistName || !stripTrailingTopic(artistName)) return [];
  const seen = new Set();
  const out = [];
  const push = (track) => {
    if (!track || typeof track !== "object") return;
    const key = track.trackId || track.trackRef || track.title;
    if (!key || seen.has(key)) return;
    if (!exactArtistMatch(track, artistName)) return;
    seen.add(key);
    out.push(track);
  };
  for (const t of favorites || []) push(t);
  for (const pl of personalPlaylists || []) {
    for (const t of pl.tracks || []) push(t);
  }
  for (const t of recent || []) push(t);
  return out.slice(0, 12);
}

export function renderArtistView({
  els,
  artistQuery,
  artistLoading,
  artistData,
  artistError,
  libraryData,
  onSearchArtist,
  onOpenAlbum,
  onPlayTrack,
  onPlayNext,
  onToggleFavorite,
  isFavorite,
  bindContextMenu,
}) {
  clearChildren(els.catalogBody);
  els.catalogHeading.textContent = "Artiste";
  els.catalogCount.textContent = "";
  els.catalogPanel.setAttribute("aria-busy", artistLoading ? "true" : "false");
  if (els.catalogQueueAll) {
    els.catalogQueueAll.hidden = true;
  }

  if (artistLoading) {
    els.catalogBody.appendChild(
      createStateCard(
        "Chargement de la fiche…",
        "Recherche des informations pour « " + artistQuery + " ».",
        null,
        null
      )
    );
    return;
  }

  const artistName = (artistData && artistData.name) || artistQuery || "Artiste";
  const matchedTracks = collectMatchingLibraryTracks(artistName, libraryData || {});

  if (artistData) {
    const hero = el("section", "artist-hero");
    const portraitWrap = el("div", "artist-portrait-wrap");
    const portrait = artistData.thumbDataUri
      ? createThumb(artistData.thumbDataUri, "artist-portrait")
      : null;
    if (portrait) {
      portraitWrap.appendChild(portrait);
    } else {
      portraitWrap.appendChild(
        el("span", "artist-portrait-placeholder", artistName.slice(0, 1).toUpperCase())
      );
    }
    hero.appendChild(portraitWrap);

    const copy = el("div", "artist-hero-copy");
    const badgeRow = el("div", "artist-badge-row");
    badgeRow.appendChild(
      el(
        "span",
        "artist-source-badge",
        artistData.thumbDataUri ? "Portrait vérifié · TheAudioDB" : "Fiche vérifiée · TheAudioDB"
      )
    );
    copy.appendChild(badgeRow);
    copy.appendChild(el("h3", "artist-hero-title", artistData.name));

    const chips = [
      artistData.genre,
      artistData.style && artistData.style !== artistData.genre ? artistData.style : "",
      artistData.country,
      artistData.formedYear ? "Depuis " + String(artistData.formedYear) : "",
    ].filter(Boolean);
    if (chips.length > 0) {
      const chipRow = el("div", "chip-row");
      for (const label of chips) {
        chipRow.appendChild(el("span", "meta-chip", label));
      }
      copy.appendChild(chipRow);
    }

    const actions = el("div", "artist-actions");
    const searchBtn = el("button", "welcome-action hero-pill-btn", "Rechercher ses titres");
    searchBtn.type = "button";
    searchBtn.addEventListener("click", () => onSearchArtist(artistData.name));
    actions.appendChild(searchBtn);
    copy.appendChild(actions);

    hero.appendChild(copy);
    els.catalogBody.appendChild(hero);
  } else {
    els.catalogBody.appendChild(
      createStateCard(
        artistName,
        artistError || "Aucune fiche vérifiée disponible pour cet artiste.",
        "Rechercher ses titres",
        () => onSearchArtist(artistName)
      )
    );
  }

  if (matchedTracks.length > 0) {
    const section = el("section", "home-section");
    section.appendChild(el("h3", "home-section-title", "Dans votre bibliothèque"));
    const list = el("ul", "catalog-list");
    matchedTracks.forEach((entry, idx) => {
      const li = el("li", "track-row");
      const mainBtn = el("button", "track-main");
      mainBtn.type = "button";
      mainBtn.appendChild(el("span", "track-index", formatIndex(idx)));
      const thumb = createThumb(entry.thumbnail, "thumb-track");
      if (thumb) mainBtn.appendChild(thumb);
      const meta = el("span", "track-meta");
      meta.appendChild(el("span", "track-title", entry.title || "Titre"));
      const sub = [stripTrailingTopic(entry.artist || entry.channel || ""), entry.album || ""]
        .filter(Boolean)
        .join(" · ");
      if (sub) meta.appendChild(el("span", "track-sub", sub));
      mainBtn.appendChild(meta);
      mainBtn.addEventListener("click", () => onPlayTrack(entry, artistName));
      li.appendChild(mainBtn);

      const nextBtn = el("button", "track-queue-btn", "↳");
      nextBtn.type = "button";
      nextBtn.title = "Lire ensuite";
      nextBtn.setAttribute("aria-label", "Lire ensuite : " + (entry.title || "Titre"));
      nextBtn.addEventListener("click", () => onPlayNext(entry));
      li.appendChild(nextBtn);

      const fav = isFavorite(entry);
      const favBtn = el("button", "track-queue-btn", fav ? "♥" : "♡");
      favBtn.type = "button";
      favBtn.title = fav ? "Retirer des favoris" : "Ajouter aux favoris";
      favBtn.setAttribute("aria-pressed", fav ? "true" : "false");
      favBtn.setAttribute(
        "aria-label",
        (fav ? "Retirer des favoris : " : "Ajouter aux favoris : ") + (entry.title || "Titre")
      );
      favBtn.addEventListener("click", () => onToggleFavorite(entry));
      li.appendChild(favBtn);

      if (typeof bindContextMenu === "function") {
        bindContextMenu(li, entry, { originLabel: artistName });
      }
      list.appendChild(li);
    });
    section.appendChild(list);
    els.catalogBody.appendChild(section);
  }

  const albumMap = new Map();
  for (const t of matchedTracks) {
    const albumTitle = t && typeof t.album === "string" ? t.album.trim() : "";
    if (!albumTitle) continue;
    const key = albumTitle.toLowerCase();
    if (!albumMap.has(key)) {
      albumMap.set(key, {
        title: albumTitle,
        artist: artistName,
        thumbnail: t.thumbnail || null,
        year: t.year || null,
        genre: (artistData && artistData.genre) || "",
        tracks: [],
      });
    }
    const bucket = albumMap.get(key);
    if (!bucket.thumbnail && t.thumbnail) bucket.thumbnail = t.thumbnail;
    bucket.tracks.push(t);
  }
  if (albumMap.size > 0 && typeof onOpenAlbum === "function") {
    const albumSec = el("section", "home-section");
    albumSec.appendChild(el("h3", "home-section-title", "Albums dans votre bibliothèque"));
    const grid = el("div", "home-grid");
    for (const album of albumMap.values()) {
      const card = el("button", "home-card");
      card.type = "button";
      const thumb = createThumb(album.thumbnail, "thumb-home-card");
      if (thumb) {
        card.appendChild(thumb);
      } else {
        const placeholder = el("span", "home-card-placeholder", album.title.slice(0, 1).toUpperCase());
        card.appendChild(placeholder);
      }
      card.appendChild(el("span", "home-card-title", album.title));
      card.appendChild(
        el(
          "span",
          "home-card-sub",
          album.tracks.length + (album.tracks.length > 1 ? " titres" : " titre")
        )
      );
      card.addEventListener("click", () => onOpenAlbum(album));
      grid.appendChild(card);
    }
    albumSec.appendChild(grid);
    els.catalogBody.appendChild(albumSec);
  }

  if (artistData && artistData.biography) {
    const bioSection = el("section", "home-section");
    const details = document.createElement("details");
    details.className = "artist-bio-card";
    details.open = true;
    const summary = el("summary", "artist-bio-summary", "Biographie");
    details.appendChild(summary);
    details.appendChild(el("p", "artist-bio-text", artistData.biography));
    bioSection.appendChild(details);
    els.catalogBody.appendChild(bioSection);
  }
}

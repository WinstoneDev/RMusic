/* RMusic Studio — Vue Album dédiée (0.6.2 / R28, sans donnée fictive). */
import { clearChildren, createStateCard, createThumb, el, formatIndex } from "./dom.js";
import { stripTrailingTopic } from "./artist_credits.js";

/**
 * Trie les pistes d'un album par numéro de disque puis numéro de piste,
 * tout en préservant l'ordre d'origine lorsque les numéros sont absents.
 */
export function sortAlbumTracks(tracks) {
  return (Array.isArray(tracks) ? tracks : [])
    .map((track, idx) => ({ track, idx }))
    .sort((a, b) => {
      const dA = Number.isInteger(a.track.discNumber) ? a.track.discNumber : 1;
      const dB = Number.isInteger(b.track.discNumber) ? b.track.discNumber : 1;
      if (dA !== dB) return dA - dB;
      const tA = Number.isInteger(a.track.trackNumber) ? a.track.trackNumber : Number.MAX_SAFE_INTEGER;
      const tB = Number.isInteger(b.track.trackNumber) ? b.track.trackNumber : Number.MAX_SAFE_INTEGER;
      if (tA !== tB) return tA - tB;
      return a.idx - b.idx;
    })
    .map((entry) => entry.track);
}

export function renderAlbumView({
  els,
  album,
  onBack,
  onOpenArtist,
  onPlayTrack,
  onPlayAll,
  onPlayNext,
}) {
  clearChildren(els.catalogBody);
  const title = album && album.title ? String(album.title).trim() : "Album";
  const artistName = album && album.artist ? stripTrailingTopic(String(album.artist)) : "";
  els.catalogHeading.textContent = title;
  const sorted = sortAlbumTracks(album && album.tracks);
  els.catalogCount.textContent = String(sorted.length);
  if (els.catalogQueueAll) {
    els.catalogQueueAll.hidden = true;
  }

  const hero = el("section", "artist-hero");
  const cover = album && album.thumbnail ? createThumb(album.thumbnail, "thumb-stage") : null;
  if (cover) hero.appendChild(cover);

  const info = el("div", "artist-hero-meta");
  info.appendChild(el("h2", "artist-hero-name", title));
  if (artistName) {
    const artistBtn = el("button", "home-section-link", artistName);
    artistBtn.type = "button";
    artistBtn.addEventListener("click", () => {
      if (typeof onOpenArtist === "function") onOpenArtist(artistName);
    });
    info.appendChild(artistBtn);
  }
  const chips = [album && album.year, album && album.genre, album && album.edition]
    .filter(Boolean)
    .map(String);
  if (chips.length > 0) {
    const row = el("div", "artist-chips");
    chips.forEach((chip) => row.appendChild(el("span", "status-pill", chip)));
    info.appendChild(row);
  }

  const actions = el("div", "settings-card-actions");
  if (typeof onBack === "function") {
    const backBtn = el("button", "btn-header-action", "Retour");
    backBtn.type = "button";
    backBtn.addEventListener("click", onBack);
    actions.appendChild(backBtn);
  }
  const playable = sorted.filter((t) => t && t.availability !== "unavailable");
  if (playable.length > 0 && typeof onPlayAll === "function") {
    const playAllBtn = el("button", "btn-header-action", "Tout lire");
    playAllBtn.type = "button";
    playAllBtn.addEventListener("click", () => onPlayAll(playable, title));
    actions.appendChild(playAllBtn);
  }
  info.appendChild(actions);
  hero.appendChild(info);
  els.catalogBody.appendChild(hero);

  if (sorted.length === 0) {
    els.catalogBody.appendChild(
      createStateCard("Aucune piste disponible", "Aucune piste vérifiée n’est associée à cet album.")
    );
    return;
  }

  const list = el("ul", "catalog-list");
  let currentDisc = null;
  sorted.forEach((track, idx) => {
    const disc = Number.isInteger(track.discNumber) ? track.discNumber : null;
    if (disc !== null && disc !== currentDisc) {
      currentDisc = disc;
      const sep = el("li", "queue-section-label", "Disque " + disc);
      sep.setAttribute("role", "presentation");
      list.appendChild(sep);
    }
    const unavailable = track.availability === "unavailable";
    const li = el("li", "track-row");
    const mainBtn = el("button", "track-main");
    mainBtn.type = "button";
    mainBtn.disabled = unavailable;
    mainBtn.appendChild(
      el("span", "track-index", formatIndex(Number.isInteger(track.trackNumber) ? track.trackNumber - 1 : idx))
    );
    const meta = el("span", "track-meta");
    meta.appendChild(el("span", "track-title", track.title || "Titre"));
    const sub = [stripTrailingTopic(track.artist || track.channel || ""), unavailable ? "Indisponible" : ""]
      .filter(Boolean)
      .join(" · ");
    if (sub) meta.appendChild(el("span", "track-sub", sub));
    mainBtn.appendChild(meta);
    mainBtn.addEventListener("click", () => {
      if (!unavailable && typeof onPlayTrack === "function") onPlayTrack(track, title);
    });
    li.appendChild(mainBtn);

    if (!unavailable && typeof onPlayNext === "function") {
      const nextBtn = el("button", "track-queue-btn", "↳");
      nextBtn.type = "button";
      nextBtn.title = "Lire ensuite";
      nextBtn.setAttribute("aria-label", "Lire ensuite : " + (track.title || "Titre"));
      nextBtn.addEventListener("click", () => onPlayNext(track));
      li.appendChild(nextBtn);
    }
    list.appendChild(li);
  });
  els.catalogBody.appendChild(list);
}

/*
 * Tests hors ligne du magasin de playlists personnelles RMusic (`ui/personal_playlists.js`, 0.4.4).
 */
import { createPersonalPlaylistsStore } from "../personal_playlists.js";

function assert(cond, message) {
  if (!cond) {
    throw new Error("Échec d’assertion : " + message);
  }
}

function makeMemoryStorage() {
  const map = new Map();
  return {
    getItem: (k) => (map.has(k) ? map.get(k) : null),
    setItem: (k, v) => {
      map.set(k, String(v));
    },
  };
}

export async function runPersonalPlaylistsTests() {
  const storage = makeMemoryStorage();
  let t = 5000;
  const store = createPersonalPlaylistsStore({ storage, now: () => (t += 100) });

  // 1. Création, rejet nom vide, renommage, suppression
  assert(store.create("   ") === null, "nom vide rejeté");
  const pl = store.create("  Mes classiques  ");
  assert(pl && pl.name === "Mes classiques", "playlist créée avec nom nettoyé");
  assert(store.rename(pl.id, "Essentiels") === true, "renommage OK");
  assert(store.get(pl.id).name === "Essentiels", "nouveau nom conservé");

  // 2. Ajout piste, rejet URL brute, dédoublonnage par trackId
  const bad = store.addTrack(pl.id, { trackRef: "https://evil.example/x", title: "Bad" });
  assert(bad.ok === false, "URL brute rejetée");
  const first = store.addTrack(pl.id, {
    trackRef: "trk_1_1",
    trackId: "yt_same_99",
    title: "Track One",
    channel: "Artist A",
    thumbnail: "https://evil.example/thumb.jpg",
  });
  assert(first.ok === true && first.duplicate === false, "premier ajout OK");
  assert(!first.playlist.tracks[0].thumbnail, "miniature distante rejetée");

  const dup = store.addTrack(pl.id, {
    trackRef: "trk_4_99",
    trackId: "yt_same_99",
    title: "Track One",
    channel: "Artist A",
  });
  assert(dup.ok === false && dup.duplicate === true, "doublon trackId bloqué");
  assert(store.get(pl.id).tracks.length === 1, "un seul titre présent");

  // 3. Persistance au rechargement et retrait par trackId
  const reloaded = createPersonalPlaylistsStore({ storage });
  assert(reloaded.list().length === 1, "persistance playlist OK");
  assert(reloaded.list()[0].name === "Essentiels", "nom persisté");
  assert(reloaded.list()[0].tracks.length === 1, "pistes persistées");
  assert(reloaded.removeTrack(pl.id, "yt_same_99") === true, "retrait par trackId OK");
  assert(reloaded.get(pl.id).tracks.length === 0, "playlist vide après retrait");

  // 4. Suppression
  assert(reloaded.remove(pl.id) === true, "suppression OK");
  assert(reloaded.list().length === 0, "aucune playlist restante");

  console.log("OK personal playlists store tests (create, rename, remove, trackId dedup, sanitize, persist)");
  console.log("ALL_PERSONAL_PLAYLISTS_TESTS_OK");
}

if (process.argv[1] && process.argv[1].endsWith("personal_playlists.test.js")) {
  runPersonalPlaylistsTests().catch((err) => {
    console.error("FAIL:", err);
    process.exit(1);
  });
}

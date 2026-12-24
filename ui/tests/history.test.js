/*
 * Tests hors ligne du magasin d'historique et de favoris (`ui/history.js`, 0.3.2).
 */
import { createLibraryStore, MAX_HISTORY_ITEMS } from "../history.js";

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

export async function runHistoryTests() {
  const storage = makeMemoryStorage();
  let t = 1000;
  const store = createLibraryStore({ storage, now: () => (t += 100) });

  // 1. Rejette les pistes sans trackRef valide ou contenant une URL brute
  assert(store.recordPlay(null) === null, "null doit être rejeté");
  assert(store.recordPlay({ trackRef: "https://evil.example/x", title: "Bad" }) === null, "URL brute rejetée");
  assert(store.getRecent().length === 0, "historique vide après rejets");

  // 2. Enregistre, dédoublonne consécutivement et conserve la persistance
  store.recordPlay({ trackRef: "trk_1", title: "One", channel: "Artist 1" });
  store.recordPlay({ trackRef: "trk_1", title: "One", channel: "Artist 1" });
  assert(store.getRecent().length === 1, "deux écoutes consécutives du même titre sont dédoublonnées");
  store.recordPlay({ trackRef: "trk_2", title: "Two", channel: "Artist 2" });
  assert(store.getLastTrack().trackRef === "trk_2", "trk_2 doit être le dernier titre écouté");

  // Rechargement depuis storage
  const reloaded = createLibraryStore({ storage });
  assert(reloaded.getRecent().length === 2, "l'historique doit persister dans le storage");
  assert(reloaded.getLastTrack().trackRef === "trk_2", "ordre persistant préservé");

  // 3. Favoris : ajout, vérification, retrait et persistance
  assert(reloaded.isFavorite("trk_1") === false, "trk_1 pas encore favori");
  assert(reloaded.toggleFavorite({ trackRef: "trk_1", title: "One", channel: "Artist 1", thumbnail: "https://evil.example/a.jpg" }) === true, "ajout favori");
  assert(reloaded.isFavorite("trk_1") === true, "trk_1 doit être favori");
  assert(!reloaded.getFavorites()[0].thumbnail, "miniature distante rejetée");
  assert(reloaded.toggleFavorite({ trackRef: "trk_1", title: "One" }) === false, "retrait favori");
  assert(reloaded.getFavorites().length === 0, "plus aucun favori");

  // 4. Identité stable trackId : deux trackRef différents = même favori (aucun doublon)
  assert(
    reloaded.toggleFavorite({
      trackRef: "trk_2_1",
      trackId: "yt_same_001",
      title: "Comfortably Numb",
      channel: "Pink Floyd",
    }) === true,
    "ajout favori avec trackId"
  );
  assert(
    reloaded.isFavorite({ trackRef: "trk_2_53", trackId: "yt_same_001" }) === true,
    "reconnait le favori malgré un trackRef différent"
  );
  assert(reloaded.isFavorite("yt_same_001") === true, "reconnait aussi par trackId brut");
  assert(
    reloaded.toggleFavorite({
      trackRef: "trk_4_7",
      trackId: "yt_same_001",
      title: "Comfortably Numb",
      channel: "Pink Floyd",
    }) === false,
    "retire le favori existant au lieu de créer un doublon"
  );
  assert(reloaded.getFavorites().length === 0, "aucun doublon de favori");

  // 5. Session persistante (sans jeton ni lecture auto)
  reloaded.saveSession({
    currentTrack: { trackRef: "trk_9", trackId: "yt_sess", title: "Session Song", channel: "Artist" },
    positionMs: 42100,
    queueEntries: [
      { trackRef: "trk_9", trackId: "yt_sess", title: "Session Song" },
      { trackRef: "https://evil.example/bad", title: "Bad" },
    ],
    queueIndex: 0,
    shuffle: true,
    repeat: "all",
    volume: 0.75,
  });
  const loadedSession = createLibraryStore({ storage }).loadSession();
  assert(loadedSession !== null, "session doit persister");
  assert(loadedSession.currentTrack.trackId === "yt_sess", "currentTrack persisté");
  assert(loadedSession.positionMs === 42100, "positionMs persisté");
  assert(loadedSession.queueEntries.length === 1, "URL brute filtrée de la file persistée");
  assert(loadedSession.shuffle === true && loadedSession.repeat === "all", "modes shuffle/repeat persistés");
  assert(loadedSession.volume === 0.75, "volume persisté");

  // 6. Borne MAX_HISTORY_ITEMS
  for (let i = 0; i < MAX_HISTORY_ITEMS + 15; i += 1) {
    reloaded.recordPlay({ trackRef: "trk_cap_" + i, title: "T" + i });
  }
  assert(reloaded.getRecent().length === MAX_HISTORY_ITEMS, "historique borné à MAX_HISTORY_ITEMS");

  console.log("OK history & favorites store tests (sanitize, dedup, trackId, session, persist, cap)");
  console.log("ALL_HISTORY_TESTS_OK");
}

if (process.argv[1] && process.argv[1].endsWith("history.test.js")) {
  runHistoryTests().catch((err) => {
    console.error("FAIL:", err);
    process.exit(1);
  });
}

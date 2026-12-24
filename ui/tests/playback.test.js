/*
 * Tests hors ligne du contrôleur de lecture unifié (`ui/playback.js`, 0.3.1).
 *
 * Couvre :
 * - Enchaînement automatique sur fin naturelle confirmée (`endedSeq`)
 * - Non-répétition sur `endedSeq` dupliqué ou initial
 * - Priorité de la file sur le clic manuel et échec de sélection
 * - Protection contre les changements rapides (A → B → C)
 * - Actions Lire ensuite (`playNext`) et Ajouter à la fin (`addToEnd`)
 * - Bouton Précédent cohérent via l'historique de lecture
 * - Modes aléatoire (`shuffle`) et répétition (`off`, `all`, `one`)
 */
import { createSessionQueue } from "../queue.js";
import { createPlaybackController } from "../playback.js";

function assert(cond, message) {
  if (!cond) {
    throw new Error("Échec d’assertion : " + message);
  }
}

function makeFakePlaylists() {
  let currentEntryId = null;
  return {
    getSnapshot: () => ({ currentEntryId }),
    markEntryCurrent: (id) => {
      currentEntryId = id;
    },
  };
}

function track(id, title = id) {
  return { trackRef: "trk_" + id, title, channel: "Artiste " + id, availability: "candidate" };
}

export async function runPlaybackTests() {
  // 1. Enchaînement naturel A -> B -> C via endedSeq (sans double déclenchement)
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const selected = [];
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async (t) => {
        selected.push(t.trackRef);
        return { ok: true };
      },
    });
    const a = ctrl.addToEnd(track("A"));
    ctrl.addToEnd(track("B"));
    ctrl.addToEnd(track("C"));
    await ctrl.selectEntry(a.track, { entryId: a.entryId });

    // Premier snapshot avec endedSeq=2 ne doit pas déclencher de saut.
    ctrl.handlePlaybackSnapshot({ endedSeq: 2 });
    assert(selected.length === 1 && selected[0] === "trk_A", "le snapshot initial ne doit pas sauter");

    // endedSeq passe à 3 -> avance vers B.
    ctrl.handlePlaybackSnapshot({ endedSeq: 3 });
    await new Promise((r) => setTimeout(r, 0));
    assert(selected[1] === "trk_B", "fin naturelle 1 : doit avancer vers B");

    // Même endedSeq=3 -> aucun double saut.
    ctrl.handlePlaybackSnapshot({ endedSeq: 3 });
    await new Promise((r) => setTimeout(r, 0));
    assert(selected.length === 2, "endedSeq dupliqué ne doit pas double-avancer");

    // endedSeq passe à 4 -> avance vers C.
    ctrl.handlePlaybackSnapshot({ endedSeq: 4 });
    await new Promise((r) => setTimeout(r, 0));
    assert(selected[2] === "trk_C", "fin naturelle 2 : doit avancer vers C");
  }

  // 2. Échec de sélection : la file n'avance pas
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const notices = [];
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async (t) => (t.trackRef === "trk_B" ? { ok: false, code: "player" } : { ok: true }),
      onNotice: (m) => notices.push(m),
    });
    const a = ctrl.addToEnd(track("A"));
    ctrl.addToEnd(track("B"));
    await ctrl.selectEntry(a.track, { entryId: a.entryId });
    const res = await ctrl.advanceNext();
    assert(!res.ok, "échec de sélection doit retourner ok=false");
    assert(playlists.getSnapshot().currentEntryId === a.entryId, "la file ne doit pas avancer après échec");
    assert(notices.length === 1, "un message d'erreur doit être émis");
  }

  // 3. Protection contre les changements rapides (A lent ignoré après B)
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    let resolveA;
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: (t) => {
        if (t.trackRef === "trk_A") {
          return new Promise((resolve) => {
            resolveA = () => resolve({ ok: true });
          });
        }
        return Promise.resolve({ ok: true });
      },
    });
    const pA = ctrl.selectEntry(track("A"));
    const pB = ctrl.selectEntry(track("B"));
    const resB = await pB;
    resolveA();
    const resA = await pA;
    assert(resB.ok === true, "la dernière sélection (B) doit réussir");
    assert(resA.dropped === true, "la sélection périmée (A) doit être ignorée");
    assert(ctrl.getState().currentTrack.trackRef === "trk_B", "B doit rester le titre courant");
  }

  // 4. playNext insère immédiatement après le titre courant
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async () => ({ ok: true }),
    });
    const a = ctrl.addToEnd(track("A"));
    ctrl.addToEnd(track("C"));
    await ctrl.selectEntry(a.track, { entryId: a.entryId });
    ctrl.playNext(track("B"));
    const order = queue.snapshot().entries.map((e) => e.track.trackRef);
    assert(order.join(",") === "trk_A,trk_B,trk_C", "playNext doit insérer B entre A et C : " + order.join(","));
  }

  // 5. goPrevious revient dans l'historique
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async () => ({ ok: true }),
    });
    const a = ctrl.addToEnd(track("A"));
    ctrl.addToEnd(track("B"));
    await ctrl.selectEntry(a.track, { entryId: a.entryId });
    await ctrl.advanceNext();
    assert(ctrl.getState().currentTrack.trackRef === "trk_B", "titre courant doit être B");
    const prev = await ctrl.goPrevious();
    assert(prev.ok && ctrl.getState().currentTrack.trackRef === "trk_A", "goPrevious doit revenir sur A");
  }

  // 6. Répétition `one` / `all` et aléatoire
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async () => ({ ok: true }),
      random: () => 0.99,
    });
    const a = ctrl.addToEnd(track("A"));
    ctrl.addToEnd(track("B"));
    await ctrl.selectEntry(a.track, { entryId: a.entryId });

    assert(ctrl.cycleRepeat() === "all", "cycleRepeat #1 -> all");
    assert(ctrl.cycleRepeat() === "one", "cycleRepeat #2 -> one");
    const oneAuto = ctrl.findNextCandidate({ fromAutoEnd: true });
    assert(oneAuto && oneAuto.track.trackRef === "trk_A", "repeat=one en fin auto doit rejouer A");
    const oneManual = ctrl.findNextCandidate({ fromAutoEnd: false });
    assert(oneManual && oneManual.track.trackRef === "trk_B", "repeat=one en clic manuel doit passer à B");

    // Retour en off puis all pour tester le bouclage
    ctrl.cycleRepeat(); // off
    ctrl.cycleRepeat(); // all
    await ctrl.advanceNext(); // B
    const wrap = ctrl.findNextCandidate({ fromAutoEnd: true });
    assert(wrap && wrap.track.trackRef === "trk_A", "repeat=all à la fin doit boucler sur A");

    // Shuffle ne doit pas re-choisir le titre courant quand plusieurs titres existent
    ctrl.toggleShuffle();
    const shuf = ctrl.findNextCandidate({ fromAutoEnd: false });
    assert(shuf && shuf.track.trackRef === "trk_A", "shuffle doit choisir un autre titre que B");
  }

  // 7. ensureInQueue : le morceau joué est toujours présent et courant dans la file RMusic
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async () => ({ ok: true }),
    });
    const tX = track("X");
    const entry = ctrl.ensureInQueue(tX, { position: "next" });
    assert(entry && entry.track.trackRef === "trk_X", "ensureInQueue doit ajouter X à la file");
    await ctrl.selectEntry(tX, { entryId: entry.entryId });
    assert(
      playlists.getSnapshot().currentEntryId === entry.entryId,
      "X doit être marqué comme l'entrée courante de la file RMusic"
    );
    const same = ctrl.ensureInQueue(tX, { position: "next" });
    assert(same.entryId === entry.entryId, "ensureInQueue doit réutiliser l'entrée existante");
  }

  console.log("OK playback controller tests (auto-end, dedup, stale guard, playNext, prev, repeat, shuffle, ensureInQueue)");
  console.log("ALL_PLAYBACK_TESTS_OK");
}

if (import.meta.url === `file://${process.argv[1]}` || (process.argv[1] && process.argv[1].endsWith("playback.test.js"))) {
  runPlaybackTests().catch((err) => {
    console.error("FAIL:", err);
    process.exit(1);
  });
}

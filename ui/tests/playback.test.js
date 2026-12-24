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

  // 8. Écoute qualifiée : 30s (ou 50% pour court < 60s), ignore clic/pause/seek/autre piste
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const qualified = [];
    let wall = 0;
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async () => ({ ok: true }),
      onQualifiedPlay: (t) => qualified.push(t.trackRef),
      now: () => wall,
    });
    const tLong = { ...track("LONG"), trackId: "yt_long", durationMs: 180_000 };
    await ctrl.selectEntry(tLong);
    assert(qualified.length === 0, "le simple clic ne doit pas qualifier l'écoute");

    // 10s en pause -> ne compte pas
    ctrl.handlePlaybackSnapshot({ status: "paused", positionMs: 10_000, durationMs: 180_000, currentTrack: tLong, endedSeq: 0 });
    assert(qualified.length === 0, "en pause ne qualifie pas");

    // Progression par pas de 3s jusqu'à 27s -> pas encore qualifié
    for (let pos = 13_000; pos <= 37_000; pos += 3_000) {
      wall += 3_000;
      ctrl.handlePlaybackSnapshot({ status: "playing", positionMs: pos, durationMs: 180_000, currentTrack: tLong, endedSeq: 0 });
    }
    assert(qualified.length === 0, "27s écoutées ne suffisent pas");

    // Gros saut (seek +40s) -> ignoré
    wall += 1_000;
    ctrl.handlePlaybackSnapshot({ status: "playing", positionMs: 77_000, durationMs: 180_000, currentTrack: tLong, endedSeq: 0 });
    assert(qualified.length === 0, "un seek de 40s ne doit pas qualifier l'écoute");

    // +3s réels -> 30s atteintes -> qualifié une seule fois
    wall += 3_000;
    ctrl.handlePlaybackSnapshot({ status: "playing", positionMs: 80_000, durationMs: 180_000, currentTrack: tLong, endedSeq: 0 });
    assert(qualified.length === 1 && qualified[0] === "trk_LONG", "30s réelles doivent qualifier l'écoute");
    wall += 3_000;
    ctrl.handlePlaybackSnapshot({ status: "playing", positionMs: 83_000, durationMs: 180_000, currentTrack: tLong, endedSeq: 0 });
    assert(qualified.length === 1, "ne doit qualifier qu'une seule fois par écoute");
  }

  // 9. Permutation aléatoire stable (sans répétition prématurée, aperçu constant, fin en repeat=off)
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async () => ({ ok: true }),
      random: () => 0.42,
    });
    const a = ctrl.addToEnd(track("A"));
    ctrl.addToEnd(track("B"));
    ctrl.addToEnd(track("C"));
    ctrl.addToEnd(track("D"));
    await ctrl.selectEntry(a.track, { entryId: a.entryId });
    ctrl.toggleShuffle();

    const peek1 = ctrl.findNextCandidate();
    const peek2 = ctrl.findNextCandidate();
    assert(peek1 && peek2 && peek1.entryId === peek2.entryId, "l'aperçu aléatoire doit être stable");

    const seen = new Set(["trk_A"]);
    for (let i = 0; i < 3; i += 1) {
      const res = await ctrl.advanceNext({ fromAutoEnd: true });
      assert(res.ok, "chaque titre restant doit être lu : step " + i);
      seen.add(res.track.trackRef);
    }
    assert(seen.size === 4, "les 4 titres doivent être parcourus sans répétition");
    const afterEnd = ctrl.findNextCandidate({ fromAutoEnd: true });
    assert(afterEnd === null, "en repeat=off, la file se termine après la permutation complète");
  }

  // 10. Corrélation de fin naturelle (endedTrackId / endedCause)
  {
    const queue = createSessionQueue();
    const playlists = makeFakePlaylists();
    const ctrl = createPlaybackController({
      queue,
      playlists,
      selectTrack: async () => ({ ok: true }),
    });
    const tA = { ...track("A"), trackId: "yt_A" };
    const tB = { ...track("B"), trackId: "yt_B" };
    const a = ctrl.addToEnd(tA);
    ctrl.addToEnd(tB);
    await ctrl.selectEntry(a.track, { entryId: a.entryId });

    ctrl.handlePlaybackSnapshot({ endedSeq: 1 });
    // Fin d'une autre piste -> ignorée
    ctrl.handlePlaybackSnapshot({ endedSeq: 2, endedTrackId: "yt_OTHER", endedCause: "natural" });
    await new Promise((r) => setTimeout(r, 0));
    assert(ctrl.getState().currentTrack.trackRef === "trk_A", "une fin d'une autre piste doit être ignorée");

    // Cause non naturelle -> ignorée
    ctrl.handlePlaybackSnapshot({ endedSeq: 3, endedTrackId: "yt_A", endedCause: "error" });
    await new Promise((r) => setTimeout(r, 0));
    assert(ctrl.getState().currentTrack.trackRef === "trk_A", "une fin non naturelle doit être ignorée");

    // Fin naturelle corrélée à yt_A -> avance vers B
    ctrl.handlePlaybackSnapshot({ endedSeq: 4, endedTrackId: "yt_A", endedCause: "natural" });
    await new Promise((r) => setTimeout(r, 0));
    assert(ctrl.getState().currentTrack.trackRef === "trk_B", "une fin naturelle corrélée doit avancer vers B");
  }

  console.log("OK playback controller tests (auto-end, dedup, stale guard, playNext, prev, repeat, shuffle, ensureInQueue, qualified, correlation)");
  console.log("ALL_PLAYBACK_TESTS_OK");
}

if (import.meta.url === `file://${process.argv[1]}` || (process.argv[1] && process.argv[1].endsWith("playback.test.js"))) {
  runPlaybackTests().catch((err) => {
    console.error("FAIL:", err);
    process.exit(1);
  });
}

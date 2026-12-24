/* RMusic Studio — Contrôleur de lecture et de file d'attente unique (0.3.1).
 *
 * Module ES pur, sans dépendance ni manipulation DOM :
 * - Propriétaire unique de l'ordre de passage (file RMusic prioritaire).
 * - Enchaînement automatique sur fin naturelle confirmée (`endedSeq`).
 * - Protection contre les changements rapides (génération `selectionGen`).
 * - Historique de navigation pour un bouton Précédent cohérent.
 * - Modes aléatoire (`shuffle`) et répétition (`off` | `all` | `one`).
 * - Actions de file : `playNext` (Lire ensuite) et `addToEnd` (Ajouter à la fin).
 */

const REPEAT_MODES = Object.freeze(["off", "all", "one"]);

/**
 * Crée un contrôleur de lecture unifié.
 *
 * @param {{
 *   queue: ReturnType<import("./queue.js").createSessionQueue>,
 *   playlists: ReturnType<import("./playlists.js").createPlaylistsController>,
 *   selectTrack: (track: Record<string, unknown>) => Promise<{ ok?: boolean, dropped?: boolean, code?: string }>,
 *   playerControl?: (action: string, value?: number) => Promise<unknown>,
 *   onTrackSelected?: (track: Record<string, unknown>, originLabel: string) => void,
 *   onNotice?: (message: string) => void,
 *   onChange?: (state: ReturnType<typeof getState>) => void,
 *   random?: () => number,
 * }} deps
 */
export function createPlaybackController(deps) {
  const {
    queue,
    playlists,
    selectTrack,
    playerControl = async () => null,
    onTrackSelected = () => {},
    onNotice = () => {},
    onChange = () => {},
    random = Math.random,
  } = deps;

  /** @type {Array<{ entryId: string | null, track: Record<string, unknown> }>} */
  const history = [];
  let currentTrack = null;
  let currentEntryId = null;
  let shuffle = false;
  let repeat = "off";
  let lastEndedSeq = null;
  let selectionGen = 0;
  let advancing = false;

  function playableEntries() {
    return queue
      .snapshot()
      .entries.filter((e) => e && e.track && e.track.availability !== "unavailable");
  }

  function findNextCandidate({ fromAutoEnd = false } = {}) {
    const entries = playableEntries();
    if (entries.length === 0) {
      return null;
    }

    const activeId = currentEntryId ?? playlists.getSnapshot().currentEntryId;

    if (fromAutoEnd && repeat === "one" && activeId) {
      const same = entries.find((e) => e.entryId === activeId);
      if (same) {
        return same;
      }
    }

    if (shuffle && entries.length > 1) {
      const pool = activeId ? entries.filter((e) => e.entryId !== activeId) : entries;
      const idx = Math.min(pool.length - 1, Math.max(0, Math.floor(random() * pool.length)));
      return pool[idx];
    }

    if (activeId === null || activeId === undefined) {
      return entries[0];
    }

    const allEntries = queue.snapshot().entries;
    const currentIdx = allEntries.findIndex((e) => e && e.entryId === activeId);
    if (currentIdx === -1) {
      return entries[0];
    }
    for (let i = currentIdx + 1; i < allEntries.length; i += 1) {
      const candidate = allEntries[i];
      if (candidate && candidate.track && candidate.track.availability !== "unavailable") {
        return candidate;
      }
    }

    if (repeat === "all") {
      return entries[0];
    }
    return null;
  }

  function getState() {
    return {
      currentTrack,
      currentEntryId,
      shuffle,
      repeat,
      hasNext: findNextCandidate({ fromAutoEnd: false }) !== null,
      hasPrevious: history.length > 0,
      historyLength: history.length,
      lastEndedSeq,
    };
  }

  function emit() {
    onChange(getState());
  }

  function pushHistory(entryId, track) {
    if (!track || typeof track.trackRef !== "string") {
      return;
    }
    const last = history[history.length - 1];
    if (last && last.track.trackRef === track.trackRef && last.entryId === entryId) {
      return;
    }
    history.push({ entryId: entryId || null, track: { ...track } });
    if (history.length > 100) {
      history.shift();
    }
  }

  async function selectEntry(track, { entryId = null, originLabel = "", recordHistory = true } = {}) {
    const gen = ++selectionGen;
    const prevTrack = currentTrack;
    const prevEntryId = currentEntryId;

    const res = await selectTrack(track);
    if (gen !== selectionGen) {
      return { dropped: true };
    }
    if (!res || !res.ok) {
      return { ok: false, code: (res && res.code) || "player" };
    }

    if (recordHistory && prevTrack && prevTrack.trackRef !== track.trackRef) {
      pushHistory(prevEntryId, prevTrack);
    }
    currentTrack = { ...track };
    currentEntryId = entryId;
    if (entryId) {
      playlists.markEntryCurrent(entryId);
    }
    onTrackSelected(currentTrack, originLabel);
    emit();
    return { ok: true, entryId, track: currentTrack };
  }

  async function advanceNext({ fromAutoEnd = false } = {}) {
    if (advancing) {
      return { dropped: true };
    }
    const candidate = findNextCandidate({ fromAutoEnd });
    if (!candidate) {
      if (!fromAutoEnd) {
        onNotice("Aucun titre lisible suivant dans la file.");
      }
      emit();
      return { ok: false, code: "empty_queue" };
    }

    advancing = true;
    try {
      const res = await selectEntry(candidate.track, {
        entryId: candidate.entryId,
        originLabel: "Depuis la file",
        recordHistory: true,
      });
      if (!res.ok && !res.dropped) {
        onNotice("Impossible de lancer le titre suivant.");
      }
      return res;
    } finally {
      advancing = false;
    }
  }

  async function goPrevious({ capabilitiesPrevious = false } = {}) {
    if (history.length > 0) {
      const previous = history.pop();
      const res = await selectEntry(previous.track, {
        entryId: previous.entryId,
        originLabel: "Précédent",
        recordHistory: false,
      });
      if (!res.ok && !res.dropped) {
        history.push(previous);
        onNotice("Impossible de revenir au titre précédent.");
      }
      emit();
      return res;
    }
    if (capabilitiesPrevious) {
      try {
        await playerControl("previous");
        return { ok: true, viaProvider: true };
      } catch (_err) {
        onNotice("Impossible de revenir au titre précédent.");
        return { ok: false, code: "player" };
      }
    }
    onNotice("Aucun titre précédent dans l’historique de lecture.");
    return { ok: false, code: "empty_history" };
  }

  function handlePlaybackSnapshot(pb) {
    if (!pb || typeof pb !== "object") {
      return;
    }
    const seq = Number.isFinite(pb.endedSeq) ? pb.endedSeq : 0;
    if (lastEndedSeq === null) {
      lastEndedSeq = seq;
      emit();
      return;
    }
    if (seq > lastEndedSeq) {
      lastEndedSeq = seq;
      advanceNext({ fromAutoEnd: true });
    }
  }

  function playNext(track) {
    const added = queue.add(track);
    const entries = queue.snapshot().entries;
    const activeId = currentEntryId ?? playlists.getSnapshot().currentEntryId;
    if (activeId) {
      const currentIdx = entries.findIndex((e) => e && e.entryId === activeId);
      if (currentIdx !== -1 && currentIdx + 1 < entries.length - 1) {
        queue.move(added.entryId, currentIdx + 1);
      }
    } else if (entries.length > 1) {
      queue.move(added.entryId, 0);
    }
    emit();
    return added;
  }

  function addToEnd(track) {
    const added = queue.add(track);
    emit();
    return added;
  }

  function ensureInQueue(track, { position = "next" } = {}) {
    if (!track || typeof track.trackRef !== "string") {
      return null;
    }
    const existing = queue
      .snapshot()
      .entries.find((e) => e && e.track && e.track.trackRef === track.trackRef);
    if (existing) {
      return existing;
    }
    return position === "end" ? addToEnd(track) : playNext(track);
  }

  function toggleShuffle() {
    shuffle = !shuffle;
    emit();
    return shuffle;
  }

  function cycleRepeat() {
    const idx = REPEAT_MODES.indexOf(repeat);
    repeat = REPEAT_MODES[(idx + 1) % REPEAT_MODES.length];
    emit();
    return repeat;
  }

  function reset() {
    selectionGen += 1;
    history.length = 0;
    currentTrack = null;
    currentEntryId = null;
    lastEndedSeq = null;
    advancing = false;
    emit();
  }

  return Object.freeze({
    getState,
    findNextCandidate,
    selectEntry,
    advanceNext,
    goPrevious,
    handlePlaybackSnapshot,
    playNext,
    addToEnd,
    ensureInQueue,
    toggleShuffle,
    cycleRepeat,
    reset,
  });
}

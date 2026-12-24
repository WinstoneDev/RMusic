/* RMusic Studio — Contrôleur de lecture et de file d'attente unique (0.4.1).
 *
 * Module ES pur, sans dépendance ni manipulation DOM :
 * - Propriétaire unique de l'ordre de passage (file RMusic prioritaire).
 * - Permutation aléatoire Fisher-Yates stable (l'aperçu correspond au vrai suivant,
 *   conserve les morceaux déjà écoutés, respecte « Lire ensuite »).
 * - Enchaînement automatique sur fin naturelle confirmée (`endedSeq` + corrélation
 *   `endedTrackId` / `endedCause`).
 * - Qualification d'écoute réelle : 30 s ou 50 % pour les morceaux courts (< 60 s).
 * - Protection contre les changements rapides (génération `selectionGen`).
 * - Historique de navigation pour un bouton Précédent cohérent.
 * - Modes aléatoire (`shuffle`) et répétition (`off` | `all` | `one`).
 * - Actions de file : `playNext` (Lire ensuite) et `addToEnd` (Ajouter à la fin).
 */

const REPEAT_MODES = Object.freeze(["off", "all", "one"]);
export const QUALIFIED_PLAY_MS = 30_000;
export const SHORT_TRACK_THRESHOLD_MS = 60_000;
export const MIN_QUALIFIED_PLAY_MS = 5_000;
const MAX_POSITION_STEP_MS = 5_000;

function trackMatches(a, b) {
  if (!a || !b) {
    return false;
  }
  if (a.trackId && b.trackId) {
    return a.trackId === b.trackId;
  }
  if (a.trackRef && b.trackRef) {
    return a.trackRef === b.trackRef;
  }
  return false;
}

/**
 * Retourne le seuil (ms) nécessaire pour qualifier une écoute réelle.
 */
export function qualifiedPlayThresholdMs(durationMs) {
  if (Number.isFinite(durationMs) && durationMs > 0 && durationMs < SHORT_TRACK_THRESHOLD_MS) {
    return Math.max(MIN_QUALIFIED_PLAY_MS, Math.round(durationMs * 0.5));
  }
  return QUALIFIED_PLAY_MS;
}

/**
 * Crée un contrôleur de lecture unifié.
 *
 * @param {{
 *   queue: ReturnType<import("./queue.js").createSessionQueue>,
 *   playlists: ReturnType<import("./playlists.js").createPlaylistsController>,
 *   selectTrack: (track: Record<string, unknown>) => Promise<{ ok?: boolean, dropped?: boolean, code?: string }>,
 *   playerControl?: (action: string, value?: number) => Promise<unknown>,
 *   onTrackSelected?: (track: Record<string, unknown>, originLabel: string) => void,
 *   onQualifiedPlay?: (track: Record<string, unknown>) => void,
 *   onNotice?: (message: string) => void,
 *   onChange?: (state: ReturnType<typeof getState>) => void,
 *   random?: () => number,
 *   now?: () => number,
 * }} deps
 */
export function createPlaybackController(deps) {
  const {
    queue,
    playlists,
    selectTrack,
    playerControl = async () => null,
    onTrackSelected = () => {},
    onQualifiedPlay = () => {},
    onNotice = () => {},
    onChange = () => {},
    random = Math.random,
    now = () => Date.now(),
  } = deps;

  /** @type {Array<{ entryId: string | null, track: Record<string, unknown> }>} */
  const history = [];
  let currentTrack = null;
  let currentEntryId = null;
  let shuffle = false;
  let repeat = "off";
  let lastEndedSeq = null;
  let selectionGen = 0;
  let selectionInFlight = false;
  let advancing = false;

  /** @type {string[]} */
  let shuffleOrder = [];
  /** @type {Set<string>} */
  const shuffleVisited = new Set();
  /** @type {string | null} */
  let pinnedNextId = null;

  /** @type {null | { track: Record<string, unknown>, qualified: boolean, accumulatedMs: number, lastPositionMs: number | null, lastWallMs: number | null, durationMs: number }} */
  let playTracker = null;

  function playableEntries() {
    return queue
      .snapshot()
      .entries.filter((e) => e && e.track && e.track.availability !== "unavailable");
  }

  function shuffleArray(ids) {
    const arr = ids.slice();
    for (let i = arr.length - 1; i > 0; i -= 1) {
      const j = Math.min(i, Math.max(0, Math.floor(random() * (i + 1))));
      const tmp = arr[i];
      arr[i] = arr[j];
      arr[j] = tmp;
    }
    return arr;
  }

  function syncShuffleOrder(entries, activeId) {
    const playableSet = new Set(entries.map((e) => e.entryId));
    for (const id of Array.from(shuffleVisited)) {
      if (!playableSet.has(id)) {
        shuffleVisited.delete(id);
      }
    }
    shuffleOrder = shuffleOrder.filter((id) => playableSet.has(id) && !shuffleVisited.has(id));
    if (pinnedNextId && !playableSet.has(pinnedNextId)) {
      pinnedNextId = null;
    }
    const inOrder = new Set(shuffleOrder);
    const missing = entries
      .map((e) => e.entryId)
      .filter((id) => id !== activeId && !shuffleVisited.has(id) && !inOrder.has(id));
    if (missing.length > 0) {
      const shuffledMissing = shuffleArray(missing);
      shuffleOrder.push(...shuffledMissing);
    }
  }

  function rebuildShuffleCycle(entries, activeId) {
    shuffleVisited.clear();
    if (activeId) {
      shuffleVisited.add(activeId);
    }
    const pool = entries.map((e) => e.entryId).filter((id) => id !== activeId);
    shuffleOrder = shuffleArray(pool);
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

    if (pinnedNextId) {
      const pinned = entries.find((e) => e.entryId === pinnedNextId);
      if (pinned && pinned.entryId !== activeId) {
        return pinned;
      }
    }

    if (shuffle) {
      syncShuffleOrder(entries, activeId);
      const nextId = shuffleOrder.find((id) => id !== activeId);
      if (nextId) {
        return entries.find((e) => e.entryId === nextId) || null;
      }
      if (repeat === "all" && entries.length > 0) {
        rebuildShuffleCycle(entries, activeId);
        const wrappedId = shuffleOrder[0] || (entries.length === 1 ? entries[0].entryId : null);
        return wrappedId ? entries.find((e) => e.entryId === wrappedId) || null : null;
      }
      return null;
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

  function resetPlayTracker(track) {
    playTracker = track
      ? {
          track: { ...track },
          qualified: false,
          accumulatedMs: 0,
          lastPositionMs: null,
          lastWallMs: null,
          durationMs: Number.isFinite(track.durationMs) ? track.durationMs : 0,
        }
      : null;
  }

  function updateQualifiedPlay(pb) {
    if (!playTracker || playTracker.qualified || !pb || typeof pb !== "object") {
      return;
    }
    const snapTrack = pb.currentTrack;
    if (snapTrack && !trackMatches(snapTrack, playTracker.track)) {
      // Ne compte pas la lecture d'une autre piste (ex. transition ou pub).
      playTracker.lastWallMs = null;
      return;
    }
    if (Number.isFinite(pb.durationMs) && pb.durationMs > 0) {
      playTracker.durationMs = pb.durationMs;
    }
    const wall = now();
    if (pb.status !== "playing") {
      playTracker.lastWallMs = null;
      if (Number.isFinite(pb.positionMs) && pb.positionMs >= 0) {
        playTracker.lastPositionMs = pb.positionMs;
      }
      return;
    }

    let deltaMs = 0;
    if (Number.isFinite(pb.positionMs) && pb.positionMs >= 0) {
      if (playTracker.lastPositionMs !== null) {
        const rawDelta = pb.positionMs - playTracker.lastPositionMs;
        if (rawDelta > 0 && rawDelta <= MAX_POSITION_STEP_MS) {
          deltaMs = rawDelta;
        }
      } else if (playTracker.lastWallMs !== null) {
        const wallDelta = wall - playTracker.lastWallMs;
        if (wallDelta > 0 && wallDelta <= MAX_POSITION_STEP_MS) {
          deltaMs = wallDelta;
        }
      }
      playTracker.lastPositionMs = pb.positionMs;
    } else if (playTracker.lastWallMs !== null) {
      const wallDelta = wall - playTracker.lastWallMs;
      if (wallDelta > 0 && wallDelta <= MAX_POSITION_STEP_MS) {
        deltaMs = wallDelta;
      }
    }
    playTracker.lastWallMs = wall;
    playTracker.accumulatedMs += deltaMs;

    if (playTracker.accumulatedMs >= qualifiedPlayThresholdMs(playTracker.durationMs)) {
      playTracker.qualified = true;
      onQualifiedPlay({ ...playTracker.track });
    }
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
    if (!track || (!track.trackId && typeof track.trackRef !== "string")) {
      return;
    }
    const last = history[history.length - 1];
    if (last && trackMatches(last.track, track) && last.entryId === entryId) {
      return;
    }
    history.push({ entryId: entryId || null, track: { ...track } });
    if (history.length > 100) {
      history.shift();
    }
  }

  async function selectEntry(track, { entryId = null, originLabel = "", recordHistory = true } = {}) {
    const gen = ++selectionGen;
    selectionInFlight = true;
    const prevTrack = currentTrack;
    const prevEntryId = currentEntryId;

    let res;
    try {
      res = await selectTrack(track);
    } finally {
      if (gen === selectionGen) {
        selectionInFlight = false;
      }
    }
    if (gen !== selectionGen) {
      return { dropped: true };
    }
    if (!res || !res.ok) {
      return { ok: false, code: (res && res.code) || "player" };
    }

    if (recordHistory && prevTrack && !trackMatches(prevTrack, track)) {
      pushHistory(prevEntryId, prevTrack);
    }
    currentTrack = { ...track };
    currentEntryId = entryId;
    if (entryId) {
      if (pinnedNextId === entryId) {
        pinnedNextId = null;
      }
      shuffleVisited.add(entryId);
      shuffleOrder = shuffleOrder.filter((id) => id !== entryId);
      playlists.markEntryCurrent(entryId);
    }
    resetPlayTracker(currentTrack);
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
    updateQualifiedPlay(pb);

    const seq = Number.isFinite(pb.endedSeq) ? pb.endedSeq : 0;
    if (lastEndedSeq === null) {
      lastEndedSeq = seq;
      emit();
      return;
    }
    if (seq > lastEndedSeq) {
      lastEndedSeq = seq;
      if (selectionInFlight) {
        return;
      }
      if (pb.endedCause && pb.endedCause !== "natural") {
        return;
      }
      if (
        pb.endedTrackId &&
        currentTrack &&
        currentTrack.trackId &&
        pb.endedTrackId !== currentTrack.trackId
      ) {
        return;
      }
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
    pinnedNextId = added.entryId;
    if (shuffle) {
      shuffleOrder = [added.entryId, ...shuffleOrder.filter((id) => id !== added.entryId)];
    }
    emit();
    return added;
  }

  function addToEnd(track) {
    const added = queue.add(track);
    if (shuffle) {
      syncShuffleOrder(playableEntries(), currentEntryId ?? playlists.getSnapshot().currentEntryId);
    }
    emit();
    return added;
  }

  function ensureInQueue(track, { position = "next" } = {}) {
    if (!track || (!track.trackId && typeof track.trackRef !== "string")) {
      return null;
    }
    const existing = queue
      .snapshot()
      .entries.find((e) => e && e.track && trackMatches(e.track, track));
    if (existing) {
      return existing;
    }
    return position === "end" ? addToEnd(track) : playNext(track);
  }

  function toggleShuffle() {
    shuffle = !shuffle;
    if (shuffle) {
      const activeId = currentEntryId ?? playlists.getSnapshot().currentEntryId;
      rebuildShuffleCycle(playableEntries(), activeId);
    } else {
      shuffleOrder = [];
      shuffleVisited.clear();
    }
    emit();
    return shuffle;
  }

  function setShuffle(enabled) {
    const next = Boolean(enabled);
    if (next !== shuffle) {
      toggleShuffle();
    }
    return shuffle;
  }

  function cycleRepeat() {
    const idx = REPEAT_MODES.indexOf(repeat);
    repeat = REPEAT_MODES[(idx + 1) % REPEAT_MODES.length];
    emit();
    return repeat;
  }

  function setRepeat(mode) {
    if (REPEAT_MODES.includes(mode)) {
      repeat = mode;
      emit();
    }
    return repeat;
  }

  function reset() {
    selectionGen += 1;
    selectionInFlight = false;
    history.length = 0;
    currentTrack = null;
    currentEntryId = null;
    lastEndedSeq = null;
    advancing = false;
    shuffleOrder = [];
    shuffleVisited.clear();
    pinnedNextId = null;
    playTracker = null;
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
    setShuffle,
    cycleRepeat,
    setRepeat,
    reset,
  });
}

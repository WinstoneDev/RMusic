/* RMusic Studio — Position dans la file de séance et passage manuel (T12). */
import { findNextEntry } from "./queue.js";

/**
 * Suit l'entrée en cours de la file de séance et le passage manuel au titre suivant.
 */
export function createPlaylistsController(queue, onChange = () => {}) {
  const state = { currentEntryId: null };

  function getSnapshot() {
    return { currentEntryId: state.currentEntryId };
  }

  /**
   * Retourne la prochaine entrée lisible dans la file de séance (sans sélection automatique).
   * Les pistes marquées `unavailable` restent dans la file mais sont sautées lors du passage.
   */
  function peekNextCandidate() {
    const entries = queue.snapshot().entries;
    return findNextEntry(
      entries,
      state.currentEntryId,
      (entry) => entry && entry.track && entry.track.availability !== "unavailable"
    );
  }

  function markEntryCurrent(entryId) {
    state.currentEntryId = entryId;
    onChange(getSnapshot());
  }

  function advanceManually() {
    const nextEntry = peekNextCandidate();
    if (!nextEntry) {
      return { ok: false, code: "unavailable", entry: null };
    }
    state.currentEntryId = nextEntry.entryId;
    onChange(getSnapshot());
    return { ok: true, entry: nextEntry };
  }

  return Object.freeze({
    getSnapshot,
    peekNextCandidate,
    markEntryCurrent,
    advanceManually,
  });
}

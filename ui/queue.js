/* RMusic — File de séance temporaire en mémoire (T09)
 * Module ES sans dépendance, sans stockage persistant ni manipulation DOM.
 */

export const MAX_NOTE_LENGTH = 512;
export const MAX_GROUP_NAME_LENGTH = 120;

const FORBIDDEN_KEYS = new Set(["__proto__", "constructor", "prototype"]);

function isPlainObject(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    return false;
  }
  const proto = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

function clonePlainValue(value, seen = new WeakSet()) {
  if (value === null || typeof value !== "object") {
    return value;
  }
  if (seen.has(value)) {
    throw new TypeError("Référence circulaire non prise en charge dans la file de séance.");
  }
  seen.add(value);
  try {
    if (Array.isArray(value)) {
      return value.map((item) => clonePlainValue(item, seen));
    }
    const copy = {};
    for (const key of Object.keys(value)) {
      if (FORBIDDEN_KEYS.has(key)) {
        continue;
      }
      copy[key] = clonePlainValue(value[key], seen);
    }
    return copy;
  } finally {
    seen.delete(value);
  }
}

function deepFreeze(value) {
  if (value === null || typeof value !== "object") {
    return value;
  }
  if (Array.isArray(value)) {
    for (const item of value) {
      deepFreeze(item);
    }
  } else {
    for (const key of Object.keys(value)) {
      deepFreeze(value[key]);
    }
  }
  return Object.freeze(value);
}

function normalizeNote(note) {
  if (note === null || note === undefined) {
    return "";
  }
  if (typeof note !== "string") {
    throw new TypeError("La note doit être une chaîne de texte brut.");
  }
  const chars = Array.from(note);
  if (chars.length <= MAX_NOTE_LENGTH) {
    return note;
  }
  return chars.slice(0, MAX_NOTE_LENGTH).join("");
}

function normalizeGroupName(name) {
  if (typeof name !== "string") {
    throw new TypeError("Le nom du groupe doit être une chaîne de caractères.");
  }
  const trimmed = name.trim();
  if (trimmed.length === 0) {
    throw new RangeError("Le nom du groupe ne peut pas être vide.");
  }
  const chars = Array.from(trimmed);
  if (chars.length <= MAX_GROUP_NAME_LENGTH) {
    return trimmed;
  }
  return chars.slice(0, MAX_GROUP_NAME_LENGTH).join("");
}

function cloneEntry(entry) {
  return deepFreeze({
    entryId: entry.entryId,
    track: clonePlainValue(entry.track),
    groupId: entry.groupId,
    note: entry.note
  });
}

function cloneGroup(group) {
  return deepFreeze({
    groupId: group.groupId,
    name: group.name,
    note: group.note
  });
}

/**
 * Crée une file de séance strictement en mémoire.
 * Les objets sources ne sont jamais mutés et les doublons sont préservés.
 */
export function createSessionQueue() {
  let nextEntrySeq = 1;
  let nextGroupSeq = 1;

  /** @type {Array<{ entryId: string, track: Record<string, unknown>, groupId: string | null, note: string }>} */
  const entries = [];
  /** @type {Array<{ groupId: string, name: string, note: string }>} */
  const groups = [];

  function hasGroup(groupId) {
    return groups.some((g) => g.groupId === groupId);
  }

  function findEntryIndex(entryId) {
    return entries.findIndex((e) => e.entryId === entryId);
  }

  function findGroup(groupId) {
    return groups.find((g) => g.groupId === groupId) || null;
  }

  function resolveGroupId(groupId) {
    if (groupId === undefined || groupId === null) {
      return null;
    }
    if (typeof groupId !== "string" || !hasGroup(groupId)) {
      throw new RangeError("Groupe inconnu : " + String(groupId));
    }
    return groupId;
  }

  /**
   * Ajoute une copie défensive du morceau à la file de séance.
   * Préserve les doublons grâce à un `entryId` unique.
   */
  function add(track, groupId = null) {
    if (!isPlainObject(track)) {
      throw new TypeError("Le morceau doit être un objet simple.");
    }
    const resolvedGroupId = resolveGroupId(groupId);
    const entry = {
      entryId: "q-entry-" + String(nextEntrySeq++),
      track: clonePlainValue(track),
      groupId: resolvedGroupId,
      note: ""
    };
    entries.push(entry);
    return cloneEntry(entry);
  }

  /**
   * Retire l'entrée identifiée par `entryId`.
   * Retourne `true` si retirée, `false` sinon.
   */
  function remove(entryId) {
    const idx = findEntryIndex(entryId);
    if (idx === -1) {
      return false;
    }
    entries.splice(idx, 1);
    return true;
  }

  /**
   * Déplace une entrée vers l'index `toIndex`.
   * Avec `{ withinGroup: true }`, le déplacement s'effectue uniquement
   * parmi les entrées partageant le même groupe (les autres restent en place).
   */
  function move(entryId, toIndex, options = {}) {
    if (!Number.isFinite(toIndex)) {
      throw new TypeError("L'index cible doit être un nombre fini.");
    }
    const idx = findEntryIndex(entryId);
    if (idx === -1) {
      return false;
    }

    const withinGroup = Boolean(options && options.withinGroup);
    if (!withinGroup) {
      const target = Math.max(0, Math.min(entries.length - 1, Math.trunc(toIndex)));
      if (target === idx) {
        return false;
      }
      const [moved] = entries.splice(idx, 1);
      entries.splice(target, 0, moved);
      return true;
    }

    const groupId = entries[idx].groupId;
    const slotIndices = [];
    for (let i = 0; i < entries.length; i++) {
      if (entries[i].groupId === groupId) {
        slotIndices.push(i);
      }
    }
    const posInGroup = slotIndices.indexOf(idx);
    const targetInGroup = Math.max(0, Math.min(slotIndices.length - 1, Math.trunc(toIndex)));
    if (targetInGroup === posInGroup) {
      return false;
    }

    const groupItems = slotIndices.map((slot) => entries[slot]);
    const [moved] = groupItems.splice(posInGroup, 1);
    groupItems.splice(targetInGroup, 0, moved);
    for (let i = 0; i < slotIndices.length; i++) {
      entries[slotIndices[i]] = groupItems[i];
    }
    return true;
  }

  /**
   * Monte l'entrée d'un cran (dans la file globale ou dans son groupe).
   */
  function moveUp(entryId, options = {}) {
    const idx = findEntryIndex(entryId);
    if (idx === -1) {
      return false;
    }
    const withinGroup = Boolean(options && options.withinGroup);
    if (!withinGroup) {
      return move(entryId, idx - 1, options);
    }
    const groupId = entries[idx].groupId;
    let posInGroup = 0;
    for (let i = 0; i < idx; i++) {
      if (entries[i].groupId === groupId) {
        posInGroup++;
      }
    }
    return move(entryId, posInGroup - 1, options);
  }

  /**
   * Descend l'entrée d'un cran (dans la file globale ou dans son groupe).
   */
  function moveDown(entryId, options = {}) {
    const idx = findEntryIndex(entryId);
    if (idx === -1) {
      return false;
    }
    const withinGroup = Boolean(options && options.withinGroup);
    if (!withinGroup) {
      return move(entryId, idx + 1, options);
    }
    const groupId = entries[idx].groupId;
    let posInGroup = 0;
    for (let i = 0; i < idx; i++) {
      if (entries[i].groupId === groupId) {
        posInGroup++;
      }
    }
    return move(entryId, posInGroup + 1, options);
  }

  /**
   * Crée un groupe de séance en mémoire.
   */
  function createGroup(name) {
    const normalized = normalizeGroupName(name);
    const group = {
      groupId: "q-group-" + String(nextGroupSeq++),
      name: normalized,
      note: ""
    };
    groups.push(group);
    return cloneGroup(group);
  }

  /**
   * Renomme un groupe existant. Retourne `true` si trouvé, `false` sinon.
   */
  function renameGroup(groupId, name) {
    const group = findGroup(groupId);
    if (!group) {
      return false;
    }
    group.name = normalizeGroupName(name);
    return true;
  }

  /**
   * Supprime un groupe.
   * Par défaut (`removeEntries: false`), les entrées du groupe sont rattachées
   * au groupe par défaut `null`. Avec `{ removeEntries: true }`, elles sont retirées.
   */
  function removeGroup(groupId, options = {}) {
    const idx = groups.findIndex((g) => g.groupId === groupId);
    if (idx === -1) {
      return false;
    }
    groups.splice(idx, 1);

    const removeEntries = Boolean(options && options.removeEntries);
    if (removeEntries) {
      for (let i = entries.length - 1; i >= 0; i--) {
        if (entries[i].groupId === groupId) {
          entries.splice(i, 1);
        }
      }
    } else {
      for (const entry of entries) {
        if (entry.groupId === groupId) {
          entry.groupId = null;
        }
      }
    }
    return true;
  }

  /**
   * Rattache une entrée à un groupe existant ou au groupe par défaut (`null`).
   */
  function assignGroup(entryId, groupId) {
    const resolvedGroupId = resolveGroupId(groupId);
    const idx = findEntryIndex(entryId);
    if (idx === -1) {
      return false;
    }
    entries[idx].groupId = resolvedGroupId;
    return true;
  }

  /**
   * Définit la note texte brut d'une entrée (bornée à 512 caractères).
   */
  function setEntryNote(entryId, note) {
    const normalized = normalizeNote(note);
    const idx = findEntryIndex(entryId);
    if (idx === -1) {
      return false;
    }
    entries[idx].note = normalized;
    return true;
  }

  /**
   * Définit la note texte brut d'un groupe (bornée à 512 caractères).
   */
  function setGroupNote(groupId, note) {
    const normalized = normalizeNote(note);
    const group = findGroup(groupId);
    if (!group) {
      return false;
    }
    group.note = normalized;
    return true;
  }

  /**
   * Vide entièrement les entrées et les groupes en mémoire.
   */
  function clear() {
    entries.length = 0;
    groups.length = 0;
  }

  /**
   * Retourne une copie clonée et gelée de l'état courant.
   */
  function snapshot() {
    return deepFreeze({
      entries: entries.map(cloneEntry),
      groups: groups.map(cloneGroup)
    });
  }

  return Object.freeze({
    add,
    remove,
    move,
    moveUp,
    moveDown,
    createGroup,
    renameGroup,
    removeGroup,
    assignGroup,
    setEntryNote,
    setGroupNote,
    clear,
    snapshot
  });
}

/**
 * Retourne l'entrée suivante dans la file de séance après `currentEntryId`
 * (ou depuis le début si `currentEntryId` est null) satisfaisant `predicate`.
 * Ne modifie ni la file ni la source ; la progression reste strictement manuelle.
 */
export function findNextEntry(entries, currentEntryId = null, predicate = () => true) {
  if (!Array.isArray(entries) || entries.length === 0) {
    return null;
  }
  const startIdx =
    currentEntryId === null || currentEntryId === undefined
      ? 0
      : entries.findIndex((entry) => entry && entry.entryId === currentEntryId) + 1;
  if (startIdx < 0 || startIdx >= entries.length) {
    return null;
  }
  for (let i = startIdx; i < entries.length; i += 1) {
    const candidate = entries[i];
    if (predicate(candidate)) {
      return candidate;
    }
  }
  return null;
}

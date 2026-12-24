/* RMusic Studio — Historique de navigation interne (précédent/suivant sans réaffecter Alt+flèches). */

const MAX_NAV_HISTORY = 40;

function entryKey(entry) {
  return [
    entry.source || "",
    entry.historyTab || "",
    entry.activePersonalPlaylistId || "",
    entry.artistQuery || "",
    entry.catalogSource || "",
  ].join("|");
}

function cloneEntry(entry) {
  return {
    source: entry.source || "home",
    historyTab: entry.historyTab || "recent",
    activePersonalPlaylistId: entry.activePersonalPlaylistId || null,
    artistQuery: entry.artistQuery || "",
    catalogSource: entry.catalogSource || "search",
    libraryFilter: entry.libraryFilter || "",
    scrollTop: typeof entry.scrollTop === "number" && entry.scrollTop >= 0 ? entry.scrollTop : 0,
  };
}

export function createNavHistory(initialEntry) {
  const stack = initialEntry ? [cloneEntry(initialEntry)] : [];
  let index = stack.length - 1;

  function canBack() {
    return index > 0;
  }

  function canForward() {
    return index >= 0 && index < stack.length - 1;
  }

  function current() {
    return index >= 0 ? stack[index] : null;
  }

  function updateCurrentMeta(patch) {
    if (index < 0 || !patch || typeof patch !== "object") return;
    const cur = stack[index];
    if (typeof patch.scrollTop === "number" && patch.scrollTop >= 0) {
      cur.scrollTop = patch.scrollTop;
    }
    if (typeof patch.libraryFilter === "string") {
      cur.libraryFilter = patch.libraryFilter;
    }
  }

  function push(rawEntry) {
    const next = cloneEntry(rawEntry || {});
    if (index >= 0 && entryKey(stack[index]) === entryKey(next)) {
      stack[index] = { ...stack[index], ...next };
      return stack[index];
    }
    if (index < stack.length - 1) {
      stack.splice(index + 1);
    }
    stack.push(next);
    if (stack.length > MAX_NAV_HISTORY) {
      stack.shift();
    }
    index = stack.length - 1;
    return stack[index];
  }

  function back() {
    if (!canBack()) return null;
    index -= 1;
    return cloneEntry(stack[index]);
  }

  function forward() {
    if (!canForward()) return null;
    index += 1;
    return cloneEntry(stack[index]);
  }

  return {
    canBack,
    canForward,
    current,
    updateCurrentMeta,
    push,
    back,
    forward,
  };
}

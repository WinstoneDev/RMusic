/* RMusic Studio — Recommandations indépendantes (0.8.0, 04-ACCUEIL.md).
 * N’utilise JAMAIS de données privées, likes, historiques ou statistiques YouTube.
 * Uniquement des préférences explicitement saisies par l’utilisateur et un catalogue indépendant. */

const WEIGHTS = {
  genre: 0.4,
  artist: 0.3,
  mood: 0.2,
  novelty: 0.1,
};

function norm(value) {
  return typeof value === "string" ? value.trim().toLowerCase() : "";
}

function hashSeed(input) {
  let h = 2166136261;
  const s = String(input || "");
  for (let i = 0; i < s.length; i += 1) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

export function createEmptyPreferences() {
  return {
    genres: [],
    artists: [],
    moods: [],
    hiddenIds: [],
  };
}

export function computeIndependentRecommendations(candidates, rawPrefs, options = {}) {
  const prefs = {
    genres: new Set(((rawPrefs && rawPrefs.genres) || []).map(norm).filter(Boolean)),
    artists: new Set(((rawPrefs && rawPrefs.artists) || []).map(norm).filter(Boolean)),
    moods: new Set(((rawPrefs && rawPrefs.moods) || []).map(norm).filter(Boolean)),
    hiddenIds: new Set(((rawPrefs && rawPrefs.hiddenIds) || []).filter(Boolean)),
  };
  const limit = Math.max(1, Math.min(50, Number(options.limit) || 10));
  const seed = String(options.seed || new Date().toISOString().slice(0, 10));

  const hasGenre = prefs.genres.size > 0;
  const hasArtist = prefs.artists.size > 0;
  const hasMood = prefs.moods.size > 0;
  const hasAnyPref = hasGenre || hasArtist || hasMood;

  const seenIds = new Set();
  const scored = [];

  for (const item of candidates || []) {
    if (!item || typeof item !== "object" || item.unavailable) continue;
    const id = item.id || item.trackId;
    if (!id || seenIds.has(id) || prefs.hiddenIds.has(id)) continue;
    seenIds.add(id);

    const gVal = norm(item.genre);
    const aVal = norm(item.artist);
    const mVal = norm(item.mood);
    const novelty = typeof item.novelty === "number" ? Math.max(0, Math.min(1, item.novelty)) : 0;

    let totalWeight = WEIGHTS.novelty;
    let sum = WEIGHTS.novelty * novelty;
    const reasons = [];

    if (hasGenre) {
      totalWeight += WEIGHTS.genre;
      const match = gVal && prefs.genres.has(gVal) ? 1 : 0;
      sum += WEIGHTS.genre * match;
      if (match) reasons.push("Genre choisi : " + item.genre);
    }
    if (hasArtist) {
      totalWeight += WEIGHTS.artist;
      const match = aVal && prefs.artists.has(aVal) ? 1 : 0;
      sum += WEIGHTS.artist * match;
      if (match) reasons.push("Artiste choisi : " + item.artist);
    }
    if (hasMood) {
      totalWeight += WEIGHTS.mood;
      const match = mVal && prefs.moods.has(mVal) ? 1 : 0;
      sum += WEIGHTS.mood * match;
      if (match) reasons.push("Ambiance : " + item.mood);
    }

    const score = totalWeight > 0 ? sum / totalWeight : 0;
    const tie = hashSeed(seed + "|" + id);
    scored.push({
      item,
      artistKey: aVal || id,
      score,
      tie,
      reason: hasAnyPref
        ? reasons.join(" · ") || "Découverte"
        : "Sélection éditoriale",
    });
  }

  scored.sort((a, b) => {
    if (Math.abs(b.score - a.score) > 1e-9) return b.score - a.score;
    return a.tie - b.tie;
  });

  // Diversification : au plus 2 titres du même artiste par tranche de 10
  const result = [];
  const artistCounts = new Map();
  for (const entry of scored) {
    if (result.length >= limit) break;
    const count = artistCounts.get(entry.artistKey) || 0;
    if (count >= 2) continue;
    artistCounts.set(entry.artistKey, count + 1);
    result.push({
      ...entry.item,
      score: entry.score,
      reason: entry.reason,
    });
  }
  return result;
}

/* RMusic Studio — Crédits artistiques structurés et nettoyage `- Topic` (0.5.1). */

export function stripTrailingTopic(raw) {
  if (typeof raw !== "string") return "";
  const trimmed = raw.trim();
  if (!trimmed) return "";
  const lower = trimmed.toLowerCase();
  const pos = lower.lastIndexOf("topic");
  if (pos >= 0 && trimmed.slice(pos + 5).trim() === "") {
    const beforeTopic = trimmed.slice(0, pos).trimEnd();
    const lastChar = beforeTopic.slice(-1);
    const prevChar = beforeTopic.slice(-2, -1);
    if ((lastChar === "-" || lastChar === "–" || lastChar === "—") && /\s/.test(prevChar)) {
      const result = beforeTopic.slice(0, -1).trimEnd();
      if (result) return result;
    }
  }
  return trimmed;
}

function stripFeatPrefix(inner) {
  const lower = inner.toLowerCase();
  for (const prefix of ["featuring ", "feat. ", "feat ", "ft. ", "ft "]) {
    if (lower.startsWith(prefix)) {
      const rest = inner.slice(prefix.length).trim();
      return rest || null;
    }
  }
  return null;
}

function splitFeatList(raw) {
  return raw
    .replace(/\s+&\s+/g, ", ")
    .replace(/\s+and\s+/gi, ", ")
    .split(",")
    .map((part) => part.trim())
    .filter(Boolean);
}

export function extractFeaturedFromTitle(rawTitle) {
  if (typeof rawTitle !== "string") return { title: "", featured: [] };
  const title = rawTitle.trim();
  if (!title) return { title: "", featured: [] };

  for (const [open, close] of [
    ["(", ")"],
    ["[", "]"],
  ]) {
    let from = 0;
    while (from < title.length) {
      const start = title.indexOf(open, from);
      if (start < 0) break;
      const end = title.indexOf(close, start + 1);
      if (end < 0) break;
      const inner = title.slice(start + 1, end).trim();
      const rest = stripFeatPrefix(inner);
      if (rest) {
        const featured = splitFeatList(rest);
        if (featured.length > 0) {
          const before = title.slice(0, start).trimEnd();
          const after = title.slice(end + 1).trimStart();
          const clean = after ? before + " " + after : before;
          return { title: clean.trim(), featured };
        }
      }
      from = end + 1;
    }
  }

  const lower = title.toLowerCase();
  for (const marker of [" featuring ", " feat. ", " feat ", " ft. ", " ft "]) {
    const pos = lower.indexOf(marker);
    if (pos >= 0) {
      const before = title.slice(0, pos).trimEnd();
      const rawAfter = title.slice(pos + marker.length).trim();
      const featPart = rawAfter
        .split(" (")[0]
        .split(" [")[0]
        .split(" - ")[0]
        .trim();
      const featured = splitFeatList(featPart);
      if (before && featured.length > 0) {
        return { title: before, featured };
      }
    }
  }

  return { title, featured: [] };
}

export function parseArtistCredits(rawPrimaryChannel, rawTitle) {
  const primary = stripTrailingTopic(rawPrimaryChannel);
  const { title, featured } = extractFeaturedFromTitle(rawTitle || "");
  const credits = [];
  if (primary) {
    credits.push({ name: primary, role: "primary", order: 0 });
  }
  for (const feat of featured) {
    if (credits.some((c) => c.name.toLowerCase() === feat.toLowerCase())) continue;
    credits.push({ name: feat, role: "featured", order: credits.length });
  }
  return { title, credits };
}

export function exactArtistMatch(track, artistName) {
  const target = stripTrailingTopic(artistName).toLowerCase();
  if (!target || !track || typeof track !== "object") return false;
  const { credits } = parseArtistCredits(
    track.artist || track.channel || "",
    track.title || ""
  );
  return credits.some((c) => c.name.toLowerCase() === target);
}

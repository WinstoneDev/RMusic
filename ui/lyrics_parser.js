/* RMusic Studio — Parseur de paroles indépendant du fournisseur (0.7.0, 03-EXPERIENCE.md).
 * Supporte : texte simple, LRC (offset, multi-horodatages), Enhanced LRC (mots), TTML (mots, duos).
 * N’invente aucun horodatage. Aucun réseau. */

function parseClockMs(raw) {
  const m = /^(\d{1,2}):(\d{2})(?:[.:](\d{1,3}))?$/.exec(String(raw || "").trim());
  if (!m) return null;
  const mins = Number(m[1]);
  const secs = Number(m[2]);
  const fracRaw = m[3] || "0";
  const ms =
    fracRaw.length === 1
      ? Number(fracRaw) * 100
      : fracRaw.length === 2
        ? Number(fracRaw) * 10
        : Number(fracRaw);
  return mins * 60000 + secs * 1000 + ms;
}

function parseTtmlTimeMs(raw) {
  const s = String(raw || "").trim();
  const hms = /^(?:(\d+):)?(\d{1,2}):(\d{2})(?:\.(\d{1,3}))?$/.exec(s);
  if (hms) {
    const hrs = Number(hms[1] || 0);
    const mins = Number(hms[2]);
    const secs = Number(hms[3]);
    const frac = (hms[4] || "0").padEnd(3, "0").slice(0, 3);
    return hrs * 3600000 + mins * 60000 + secs * 1000 + Number(frac);
  }
  const sec = /^(\d+(?:\.\d+)?)s$/.exec(s);
  if (sec) return Math.round(Number(sec[1]) * 1000);
  return null;
}

function parseEnhancedWords(text, offsetMs) {
  const regex = /<(\d{1,2}:\d{2}(?:[.:]\d{1,3})?)>([^<]*)/g;
  const words = [];
  let match;
  while ((match = regex.exec(text)) !== null) {
    const ts = parseClockMs(match[1]);
    const word = match[2].trim();
    if (ts !== null && word) {
      words.push({
        timeMs: Math.max(0, ts - offsetMs),
        text: word,
      });
    }
  }
  return words;
}

export function parseLyricsDocument(raw, options = {}) {
  const text = typeof raw === "string" ? raw.trim() : "";
  if (!text) return null;
  const source = options.source || "user_import";

  // Détection TTML simple
  if (text.includes("<tt") && text.includes("<p")) {
    const lines = [];
    const pRegex = /<p\b([^>]*)>([\s\S]*?)<\/p>/gi;
    let pMatch;
    while ((pMatch = pRegex.exec(text)) !== null) {
      const attrs = pMatch[1];
      const inner = pMatch[2];
      const beginM = /\bbegin="([^"]+)"/i.exec(attrs);
      const endM = /\bend="([^"]+)"/i.exec(attrs);
      const agentM = /\b(?:ttm:)?agent="([^"]+)"/i.exec(attrs);
      const beginMs = beginM ? parseTtmlTimeMs(beginM[1]) : null;
      const endMs = endM ? parseTtmlTimeMs(endM[1]) : null;
      const voice = agentM ? agentM[1] : null;

      const words = [];
      const spanRegex = /<span\b([^>]*)>([^<]*)<\/span>/gi;
      let sMatch;
      while ((sMatch = spanRegex.exec(inner)) !== null) {
        const sb = /\bbegin="([^"]+)"/i.exec(sMatch[1]);
        const se = /\bend="([^"]+)"/i.exec(sMatch[1]);
        const wText = sMatch[2].trim();
        if (wText) {
          words.push({
            timeMs: sb ? parseTtmlTimeMs(sb[1]) : beginMs,
            endMs: se ? parseTtmlTimeMs(se[1]) : endMs,
            text: wText,
          });
        }
      }

      const plainText =
        words.length > 0
          ? words.map((w) => w.text).join(" ")
          : inner.replace(/<[^>]+>/g, " ").replace(/\s+/g, " ").trim();
      if (!plainText) continue;

      lines.push({
        timeMs: beginMs,
        endMs,
        voice,
        text: plainText,
        words: words.length > 0 ? words : undefined,
      });
    }
    if (lines.length === 0) return null;
    lines.sort((a, b) => (a.timeMs ?? 0) - (b.timeMs ?? 0));
    const hasWords = lines.some((l) => Array.isArray(l.words) && l.words.length > 0);
    return {
      format: hasWords ? "ttml_word" : "ttml",
      source,
      lines,
    };
  }

  // LRC / Enhanced LRC / texte simple
  let offsetMs = 0;
  const timed = [];
  const plain = [];
  let hasEnhancedWords = false;

  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    const offsetMatch = /^\[offset:\s*([+-]?\d+)\s*\]$/i.exec(line);
    if (offsetMatch) {
      offsetMs = Number(offsetMatch[1]) || 0;
      continue;
    }
    if (/^\[(ar|ti|al|by|re|ve|length):/i.test(line)) {
      continue;
    }

    const timestamps = [];
    let rest = line;
    while (rest.startsWith("[")) {
      const close = rest.indexOf("]");
      if (close < 0) break;
      const tag = rest.slice(1, close);
      const ts = parseClockMs(tag);
      if (ts === null) break;
      timestamps.push(ts);
      rest = rest.slice(close + 1);
    }

    if (timestamps.length === 0) {
      plain.push({ timeMs: null, text: line });
      continue;
    }

    const words = parseEnhancedWords(rest, offsetMs);
    const cleanText =
      words.length > 0
        ? words.map((w) => w.text).join(" ")
        : rest.replace(/<[^>]+>/g, "").trim();
    if (words.length > 0) hasEnhancedWords = true;

    for (const ts of timestamps) {
      timed.push({
        timeMs: Math.max(0, ts - offsetMs),
        text: cleanText,
        words: words.length > 0 ? words : undefined,
      });
    }
  }

  if (timed.length > 0) {
    timed.sort((a, b) => a.timeMs - b.timeMs);
    return {
      format: hasEnhancedWords ? "enhanced_lrc" : "lrc",
      source,
      lines: timed,
    };
  }

  if (plain.length === 0) return null;
  return {
    format: "plain",
    source,
    lines: plain,
  };
}

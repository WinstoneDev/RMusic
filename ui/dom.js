/* RMusic Studio — Utilitaires DOM purs (aucun réseau, aucune ressource externe, CSP stricte). */

export function clearChildren(node) {
  if (!node) return;
  while (node.firstChild) {
    node.removeChild(node.firstChild);
  }
}

export function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) {
    node.className = className;
  }
  if (text !== undefined && text !== null) {
    node.textContent = String(text);
  }
  return node;
}

export function formatIndex(index) {
  return String(index + 1).padStart(2, "0");
}

export function isSafeDataImage(value) {
  return (
    typeof value === "string" &&
    (value.startsWith("data:image/jpeg;base64,") ||
      value.startsWith("data:image/png;base64,") ||
      value.startsWith("data:image/webp;base64,"))
  );
}

export function createThumb(thumbnail, extraClass) {
  if (!isSafeDataImage(thumbnail)) {
    return null;
  }
  const frame = el("span", extraClass ? "thumb-frame " + extraClass : "thumb-frame");
  frame.setAttribute("aria-hidden", "true");
  const img = document.createElement("img");
  img.className = "thumb-img";
  img.src = thumbnail;
  img.alt = "";
  img.decoding = "async";
  frame.appendChild(img);
  return frame;
}

export function createPlaylistIcon() {
  const wrap = el("span", "playlist-icon");
  wrap.setAttribute("aria-hidden", "true");
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", "16");
  svg.setAttribute("height", "16");
  svg.setAttribute("focusable", "false");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", "M9 18V6l11-2v12M9 18a2 2 0 1 1-4 0 2 2 0 0 1 4 0Zm11-2a2 2 0 1 1-4 0 2 2 0 0 1 4 0Z");
  path.setAttribute("fill", "none");
  path.setAttribute("stroke", "currentColor");
  path.setAttribute("stroke-width", "1.65");
  path.setAttribute("stroke-linecap", "round");
  path.setAttribute("stroke-linejoin", "round");
  svg.appendChild(path);
  wrap.appendChild(svg);
  return wrap;
}

export function createStateCard(title, description, buttonLabel, onAction) {
  const card = el("div", "state-block");
  card.appendChild(el("p", "state-title", title));
  if (description) {
    card.appendChild(el("p", "state-text", description));
  }
  if (buttonLabel && typeof onAction === "function") {
    const btn = el("button", "btn-text-action", buttonLabel);
    btn.type = "button";
    btn.addEventListener("click", onAction);
    card.appendChild(btn);
  }
  return card;
}

export function createErrorCard(title, description, buttonLabel, onAction) {
  const card = el("div", "error-block");
  card.setAttribute("role", "alert");
  card.appendChild(el("p", "error-title", title));
  card.appendChild(el("p", "error-text", description));
  if (buttonLabel && typeof onAction === "function") {
    const btn = el("button", "btn-text-action", buttonLabel);
    btn.type = "button";
    btn.addEventListener("click", onAction);
    card.appendChild(btn);
  }
  return card;
}

export function formatRelativeDate(ts) {
  if (!ts || typeof ts !== "number") return "";
  const diff = Math.max(0, Date.now() - ts);
  const min = Math.floor(diff / 60000);
  if (min < 1) return "À l’instant";
  if (min < 60) return "Il y a " + min + " min";
  const hours = Math.floor(min / 60);
  if (hours < 24) return "Il y a " + hours + " h";
  const days = Math.floor(hours / 24);
  if (days === 1) return "Hier";
  if (days < 7) return "Il y a " + days + " j";
  try {
    return new Date(ts).toLocaleDateString("fr-FR", {
      day: "numeric",
      month: "short",
    });
  } catch (_err) {
    return "";
  }
}

/** Home presentation. No network activity, account data or provider-specific IDs. */
function node(tag, name, text) {
  const item = document.createElement(tag);
  item.className = name;
  if (text) item.textContent = text;
  return item;
}

export function createWelcome({ connected, busy, loading, hasContent, connect, explore, collection }) {
  const intro = node("div", "welcome" + (hasContent ? " returning" : ""));
  const banner = node("section", "spotlight");
  const hour = new Date().getHours();
  const heading = hasContent ? (hour >= 18 || hour < 5 ? "Bonsoir" : "Bonjour") : "À vous de jouer";
  const label = node("span", "kicker", "RMusic   /   Accueil");
  const title = node("h2", "welcome-title", heading);
  const description = node("p", "welcome-copy", connected
    ? loading ? "Chargement de vos playlists…" : "Recherchez un titre, un album ou un artiste."
    : "Connectez YouTube pour retrouver vos playlists et rechercher des titres.");
  const action = node("button", "welcome-action", connected ? "Explorer" : "Connecter YouTube");
  action.type = "button";
  action.disabled = !!busy;
  action.addEventListener("click", connected ? explore : connect);
  const copy = node("div", "spotlight-copy");
  copy.append(label, title, description, action);
  const art = node("div", "record");
  art.setAttribute("aria-hidden", "true");
  banner.append(copy, art);
  intro.append(banner);
  if (!hasContent) {
    const shortcuts = node("section", "shortcuts");
    shortcuts.setAttribute("aria-label", "Accès rapides");
    for (const [tab, name, subtitle] of [
      ["favorites", "Favoris", "Vos titres préférés"],
      ["playlists", "Mes playlists", "Créer et organiser"],
      ["recent", "Historique", "Retrouver une écoute"],
    ]) {
      const shortcut = node("button", "shortcut " + tab);
      shortcut.type = "button";
      shortcut.append(node("strong", "", name), node("span", "", subtitle));
      shortcut.addEventListener("click", () => collection(tab));
      shortcuts.append(shortcut);
    }
    intro.append(node("h3", "quick-title", "Votre bibliothèque"), shortcuts);
  }
  return intro;
}

export function finishShelves(container) {
  for (const shelf of container.querySelectorAll(".home-grid")) {
    const heading = shelf.parentElement.querySelector("h3");
    shelf.setAttribute("aria-label", heading.textContent);
    const controls = node("span", "shelf-controls");
    const arrows = [-1, 1].map((direction) => {
      const button = node("button", "shelf-arrow", direction < 0 ? "‹" : "›");
      button.type = "button";
      button.setAttribute("aria-label", heading.textContent + (direction < 0 ? " · Précédents" : " · Suivants"));
      button.addEventListener("click", () => shelf.scrollBy({ left: direction * shelf.clientWidth * 0.85 }));
      controls.append(button);
      return button;
    });
    function update() {
      const max = shelf.scrollWidth - shelf.clientWidth;
      controls.hidden = max <= 1;
      arrows[0].disabled = shelf.scrollLeft <= 1;
      arrows[1].disabled = shelf.scrollLeft >= max - 1;
    }
    shelf.before(controls);
    shelf.addEventListener("scroll", update, { passive: true });
    const observer = new ResizeObserver(update);
    observer.observe(shelf);
    update();
  }
}

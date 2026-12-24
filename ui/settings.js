/* RMusic Studio — Vue Paramètres (sans accès réseau direct ni stockage de jeton). */
import { clearChildren, el } from "./dom.js";

const SHORTCUTS = [
  ["Espace", "Lecture / Pause"],
  ["Ctrl + K", "Rechercher"],
  ["Ctrl + →", "Titre suivant"],
  ["Ctrl + ←", "Titre précédent"],
  ["Ctrl + ↑ / ↓", "Volume"],
  ["Ctrl + Q", "Afficher la file"],
  ["Ctrl + S", "Ajouter aux favoris"],
  ["Ctrl + L", "Historique / Bibliothèque"],
  ["Échap", "Fermer le menu ou quitter Écoute"],
];

export function renderSettingsView({
  els,
  connected,
  ytmSignedIn,
  onOpenYtmLogin,
  onConnect,
  onDisconnect,
}) {
  clearChildren(els.catalogBody);
  els.catalogHeading.textContent = "Paramètres";
  els.catalogCount.textContent = "";
  els.catalogPanel.setAttribute("aria-busy", "false");
  if (els.catalogQueueAll) {
    els.catalogQueueAll.hidden = true;
  }

  const wrap = el("div", "settings-grid");

  // Carte 1 : Autorisation catalogue (OAuth en mémoire)
  const aCard = el("section", "settings-card");
  const aHead = el("div", "settings-card-head");
  aHead.appendChild(el("h3", "settings-card-title", "Bibliothèque et catalogue"));
  const aPill = el("span", "status-pill", connected ? "Actif" : "Déconnecté");
  aPill.dataset.tone = connected ? "ok" : "muted";
  aHead.appendChild(aPill);
  aCard.appendChild(aHead);
  aCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      connected
        ? "Autorisation catalogue active pour cette session. Le jeton reste uniquement en mémoire vive et est effacé à la fermeture."
        : "Connectez-vous pour rechercher des titres et retrouver vos playlists automatiquement."
    )
  );
  const aBtn = el("button", "btn-header-action", connected ? "Se déconnecter" : "Se connecter");
  aBtn.type = "button";
  aBtn.addEventListener("click", () => {
    if (connected) {
      onDisconnect();
    } else {
      onConnect();
    }
  });
  aCard.appendChild(aBtn);
  wrap.appendChild(aCard);

  // Carte 2 : Session du site de lecture
  const sCard = el("section", "settings-card");
  const sHead = el("div", "settings-card-head");
  sHead.appendChild(el("h3", "settings-card-title", "Session du site de lecture"));
  const sPillText =
    ytmSignedIn === true ? "Active" : ytmSignedIn === false ? "Déconnectée" : "Vérification…";
  const sPill = el("span", "status-pill", sPillText);
  sPill.dataset.tone = ytmSignedIn === true ? "ok" : ytmSignedIn === false ? "warn" : "muted";
  sHead.appendChild(sPill);
  sCard.appendChild(sHead);
  sCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      ytmSignedIn === true
        ? "Session du site détectée comme active. Cet état est indépendant de l’autorisation catalogue."
        : ytmSignedIn === false
          ? "Session du site déconnectée. Cette session est distincte de l’autorisation catalogue."
          : "État de la session du site en cours de vérification."
    )
  );
  const sBtn = el(
    "button",
    "btn-header-action",
    ytmSignedIn === true ? "Ouvrir la session du site" : "Se connecter au site"
  );
  sBtn.type = "button";
  sBtn.addEventListener("click", onOpenYtmLogin);
  sCard.appendChild(sBtn);
  wrap.appendChild(sCard);

  // Carte 3 : Raccourcis clavier
  const kCard = el("section", "settings-card settings-card-wide");
  kCard.appendChild(el("h3", "settings-card-title", "Raccourcis clavier"));
  const kList = el("dl", "shortcut-sheet");
  for (const [keys, desc] of SHORTCUTS) {
    const row = el("div", "shortcut-sheet-row");
    const dt = el("dt", "");
    dt.appendChild(el("kbd", "keycap", keys));
    const dd = el("dd", "", desc);
    row.append(dt, dd);
    kList.appendChild(row);
  }
  kCard.appendChild(kList);
  wrap.appendChild(kCard);

  // Carte 4 : Sécurité et confidentialité
  const pCard = el("section", "settings-card settings-card-wide");
  pCard.appendChild(el("h3", "settings-card-title", "Sécurité et confidentialité"));
  pCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      "RMusic conserve vos favoris, playlists personnelles et l’historique d’écoute localement. Aucun jeton OAuth n’est écrit sur le disque et aucune ressource distante n’est chargée directement par l’interface."
    )
  );
  wrap.appendChild(pCard);

  els.catalogBody.appendChild(wrap);
}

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
  ytmWindowOpen = false,
  onOpenYtmLogin,
  onConnect,
  onDisconnect,
  independentPrefs,
  onSaveIndependentPrefs,
  onResetIndependentPrefs,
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

  // Carte 2 : Lecteur et session YouTube Music
  const sCard = el("section", "settings-card");
  const sHead = el("div", "settings-card-head");
  sHead.appendChild(el("h3", "settings-card-title", "Lecteur YouTube Music"));
  const sPillText =
    ytmSignedIn === true
      ? "Session active"
      : ytmSignedIn === false
        ? "Non connectée"
        : ytmWindowOpen
          ? "Vérification…"
          : "Lecteur officiel";
  const sPill = el("span", "status-pill", sPillText);
  sPill.dataset.tone =
    ytmSignedIn === true ? "ok" : ytmSignedIn === false ? "warn" : "muted";
  sHead.appendChild(sPill);
  sCard.appendChild(sHead);
  sCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      ytmSignedIn === true
        ? "Session du site détectée comme active. La lecture principale utilise désormais le lecteur officiel visible."
        : ytmSignedIn === false
          ? "Session du site non connectée. La lecture principale utilise le lecteur officiel visible."
          : ytmWindowOpen
            ? "Fenêtre YouTube Music ouverte : vérification de l’état de la session…"
            : "La lecture passe désormais par le lecteur officiel visible. La fenêtre YouTube Music n’est plus ouverte au démarrage."
    )
  );
  const sBtn = el(
    "button",
    "btn-header-action",
    ytmSignedIn === true ? "Ouvrir la fenêtre YouTube Music" : "Ouvrir YouTube Music (optionnel)"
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

  // Carte 4 : Préférences de découverte indépendantes (0.8.0, 04-ACCUEIL.md)
  const prefsCard = el("section", "settings-card settings-card-wide");
  prefsCard.appendChild(
    el("h3", "settings-card-title", "Préférences de découverte (indépendantes de YouTube)")
  );
  prefsCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      "Ces goûts sont saisis explicitement par vous et conservés localement. Ils ne sont jamais déduits de vos likes, abonnements ou historiques YouTube."
    )
  );
  const current = independentPrefs || { genres: [], artists: [], moods: [] };
  const makeField = (labelText, values, placeholder) => {
    const label = el("label", "settings-field");
    label.appendChild(el("span", "settings-field-label", labelText));
    const input = document.createElement("input");
    input.type = "text";
    input.className = "settings-input";
    input.placeholder = placeholder;
    input.value = Array.isArray(values) ? values.join(", ") : "";
    label.appendChild(input);
    return { label, input };
  };
  const genresField = makeField("Genres", current.genres, "ex. Indie, Jazz, Électronique");
  const artistsField = makeField("Artistes", current.artists, "ex. Alta, Lyra");
  const moodsField = makeField("Ambiances", current.moods, "ex. Focus, Nocturne, Road trip");
  prefsCard.append(genresField.label, artistsField.label, moodsField.label);

  const prefsActions = el("div", "settings-card-actions");
  const saveBtn = el("button", "btn-header-action", "Enregistrer mes goûts");
  saveBtn.type = "button";
  const splitList = (raw) =>
    String(raw || "")
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean)
      .slice(0, 20);
  saveBtn.addEventListener("click", () => {
    if (typeof onSaveIndependentPrefs === "function") {
      onSaveIndependentPrefs({
        genres: splitList(genresField.input.value),
        artists: splitList(artistsField.input.value),
        moods: splitList(moodsField.input.value),
      });
    }
  });
  const resetBtn = el("button", "btn-header-action", "Réinitialiser mes préférences");
  resetBtn.type = "button";
  resetBtn.addEventListener("click", () => {
    genresField.input.value = "";
    artistsField.input.value = "";
    moodsField.input.value = "";
    if (typeof onResetIndependentPrefs === "function") {
      onResetIndependentPrefs();
    }
  });
  prefsActions.append(saveBtn, resetBtn);
  prefsCard.appendChild(prefsActions);
  wrap.appendChild(prefsCard);

  // Carte 5 : Sécurité et confidentialité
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

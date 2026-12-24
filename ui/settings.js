/* RMusic Studio — Vue Paramètres (sans accès réseau direct). */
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
  independentPrefs,
  onSaveIndependentPrefs,
  onResetIndependentPrefs,
}) {
  clearChildren(els.catalogBody);
  els.catalogHeading.textContent = "Paramètres";
  els.catalogCount.textContent = "";
  els.catalogPanel.setAttribute("aria-busy", "false");

  const wrap = el("div", "settings-grid");

  // Carte 1 : Source musicale
  const sCard = el("section", "settings-card settings-card-wide");
  const sHead = el("div", "settings-card-head");
  sHead.appendChild(el("h3", "settings-card-title", "Source musicale"));
  const sPill = el("span", "status-pill", "Sans compte");
  sPill.dataset.tone = "ok";
  sHead.appendChild(sPill);
  sCard.appendChild(sHead);
  sCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      "La recherche, les tendances et la lecture utilisent les titres publics de YouTube Music, sans compte ni clé Google. RMusic n’est pas affilié à Google : ce service n’est pas officiel et peut cesser de fonctionner."
    )
  );
  wrap.appendChild(sCard);

  // Carte 2 : Raccourcis clavier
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

  // Carte 3 : Préférences de découverte indépendantes (0.8.0, 04-ACCUEIL.md)
  const prefsCard = el("section", "settings-card settings-card-wide");
  prefsCard.appendChild(
    el("h3", "settings-card-title", "Préférences de découverte")
  );
  prefsCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      "Ces goûts sont saisis explicitement par vous et conservés localement. Ils ne sont jamais déduits de vos écoutes."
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

  // Carte 4 : Sécurité et confidentialité
  const pCard = el("section", "settings-card settings-card-wide");
  pCard.appendChild(el("h3", "settings-card-title", "Sécurité et confidentialité"));
  pCard.appendChild(
    el(
      "p",
      "settings-card-desc",
      "RMusic conserve vos favoris, playlists personnelles et l’historique d’écoute localement. RMusic ne demande aucun compte, et aucune ressource distante n’est chargée directement par l’interface."
    )
  );
  wrap.appendChild(pCard);

  els.catalogBody.appendChild(wrap);
}

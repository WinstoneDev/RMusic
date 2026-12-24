const checks = [];
const q = (id) => document.getElementById(id);
function click(id) { q(id).click(); }
function assert(ok, label) { checks.push((ok ? "OK " : "FAIL ") + label); }
window.addEventListener("load", async () => {
  try {
    assert(document.querySelector(".spotlight"), "Accueil");
    for (const [id,label] of [["favorites","Favoris"],["personal","Mes playlists"],["history","Historique"],["yt","Recherche"],["home","Accueil"]]) {
      click("source-"+id+"-btn");
      assert(q("source-"+id+"-btn").getAttribute("aria-current")==="true",label);
      if (["favorites","personal","history"].includes(id)) assert(q("catalog-heading").textContent.startsWith(label),"Page "+label);
    }
    window.dispatchEvent(new Event("resize"));
    assert(q("studio-main").dataset.queueCollapsed==="true","File fermée");
    click("queue-open-btn");
    assert(q("queue-panel").getBoundingClientRect().width>0,"File ouverte");
    click("queue-toggle");
    assert(q("studio-main").dataset.queueCollapsed==="true","File refermée");
    click("source-settings-btn");
    await new Promise(resolve=>setTimeout(resolve,50));
    assert(q("catalog-heading").textContent.includes("Paramètres"),"Paramètres");
    click("source-home-btn");
    assert(!q("nav-back-btn").disabled, "Historique précédent actif");
    click("nav-back-btn");
    assert(q("catalog-heading").textContent.includes("Paramètres"), "Retour arrière vers Paramètres");
    click("nav-forward-btn");
    assert(document.querySelector(".spotlight"), "Avance vers Accueil");
    document.querySelector(".shortcut.favorites").click();
    assert(q("catalog-heading").textContent==="Favoris","Raccourci favoris");
    assert(document.documentElement.scrollWidth<=innerWidth,"Pas de débordement");
  } catch(e) { checks.push("FAIL "+String(e)); }
  document.body.textContent=checks.join(" · ");
});

/* Tests hors ligne du client IPC et du contrôleur de recherche/compte (T11). */
import { createStudioClient, isValidRef, normalizeErrorCode } from "../client.js";
import { createStudioController } from "../app.js";

function assert(cond, message) {
  if (!cond) {
    throw new Error("Échec d’assertion : " + message);
  }
}

function deferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export async function runSearchTests() {
  const calls = [];
  const log = [];

  // 1. Validation du client fermé
  assert(!isValidRef(""), "ref vide refusée");
  assert(!isValidRef("https://www.youtube.com/watch?v=abc"), "URL refusée comme ref");
  assert(!isValidRef("a".repeat(129)), "ref > 128 octets refusée");
  assert(isValidRef("trk_abc-123"), "ref ASCII valide acceptée");
  assert(normalizeErrorCode("quota") === "quota", "code connu préservé");
  assert(normalizeErrorCode("arbitrary-secret") === "internal", "code inconnu normalisé");

  const pendingSearches = new Map();
  const pendingSelects = new Map();
  let nextSearchShouldFail = null;

  const client = createStudioClient({
    async invoke(command, payload) {
      calls.push({ command, payload });
      if (command === "connect") {
        return { status: "connected" };
      }
      if (command === "disconnect") {
        return { status: "disconnected" };
      }
      if (command === "select") {
        const entry = pendingSelects.get(payload.trackRef);
        if (entry) {
          return entry.promise;
        }
        return { status: "opened" };
      }
      if (command === "close_player") {
        return { status: "closed" };
      }
      if (command === "search") {
        if (nextSearchShouldFail) {
          const code = nextSearchShouldFail;
          nextSearchShouldFail = null;
          throw code;
        }
        const entry = pendingSearches.get(payload.query);
        if (entry) {
          return entry.promise;
        }
        return {
          items: [
            {
              trackRef: "trk_1",
              title: "Morceau " + payload.query,
              channel: "Artiste Test",
              availability: "candidate",
            },
            {
              trackRef: "trk_2",
              title: "Indispo",
              channel: "Artiste Test",
              availability: "unavailable",
            },
          ],
          next: null,
        };
      }
      throw "invalid";
    },
  });

  // 2. Rejet local d'une requête vide ou trop longue
  const controller = createStudioController(client);
  let res = await controller.search("   ");
  assert(res.ok === false && res.code === "invalid", "recherche vide refusée");
  res = await controller.search("x".repeat(201));
  assert(res.ok === false && res.code === "invalid", "recherche > 200 refusée");
  res = await controller.search("bonjour");
  assert(res.ok === false && res.code === "signed_out", "recherche déconnectée refusée");
  assert(calls.length === 0, "aucun invoke émis pour les appels invalides");
  log.push("OK validation locale et refus déconnecté");

  // 3. Connexion explicite, recherche, sélection et fermeture sans sortie
  res = await controller.connect();
  assert(res.ok === true && controller.getSnapshot().connected === true, "connexion réussie");

  res = await controller.search("alpha");
  assert(res.ok === true && controller.getSnapshot().searchResults.length === 2, "2 résultats reçus");

  const unavailable = controller.getSnapshot().searchResults[1];
  const callsBeforeSelect = calls.length;
  res = await controller.selectTrack(unavailable);
  assert(res.ok === false && res.code === "unavailable", "piste indisponible refusée");
  assert(calls.length === callsBeforeSelect, "aucun invoke select pour piste indisponible");

  const candidate = controller.getSnapshot().searchResults[0];
  res = await controller.selectTrack(candidate);
  assert(res.ok === true && controller.getSnapshot().selectedTrack.trackRef === "trk_1", "sélection ouverte");

  res = await controller.closePlayer();
  assert(res.ok === true && controller.getSnapshot().selectedTrack === null, "lecteur fermé");
  log.push("OK connexion, recherche, sélection et fermeture");

  // 4. Réponse tardive ignorée après une nouvelle recherche
  const deferredA = deferred();
  const deferredB = deferred();
  pendingSearches.set("slow-a", deferredA);
  pendingSearches.set("fast-b", deferredB);

  const promiseA = controller.search("slow-a");
  const promiseB = controller.search("fast-b");

  deferredB.resolve({
    items: [{ trackRef: "trk_b", title: "Réponse B", channel: "Ch B", availability: "candidate" }],
    next: null,
  });
  const resB = await promiseB;
  assert(resB.ok === true, "recherche B réussie");

  deferredA.resolve({
    items: [{ trackRef: "trk_a", title: "Réponse A tardive", channel: "Ch A", availability: "candidate" }],
    next: null,
  });
  const resA = await promiseA;
  assert(resA.dropped === true, "réponse A tardive ignorée");
  assert(
    controller.getSnapshot().searchResults.length === 1 &&
      controller.getSnapshot().searchResults[0].trackRef === "trk_b",
    "l’état affiche toujours B"
  );
  log.push("OK réponse tardive ignorée");

  // 5. Réponse tardive ignorée après déconnexion
  const deferredC = deferred();
  pendingSearches.set("after-disconnect", deferredC);
  const promiseC = controller.search("after-disconnect");
  await controller.disconnect();
  assert(controller.getSnapshot().connected === false, "déconnecté");
  assert(controller.getSnapshot().searchResults.length === 0, "résultats purgés");

  deferredC.resolve({
    items: [{ trackRef: "trk_c", title: "Fantôme", channel: "Ch C", availability: "candidate" }],
    next: null,
  });
  const resC = await promiseC;
  assert(resC.dropped === true, "réponse après déconnexion ignorée");
  assert(controller.getSnapshot().searchResults.length === 0, "aucun résultat fantôme affiché");
  log.push("OK purge et réponse tardive après déconnexion");

  // 6. Sélection concurrente : seule la dernière est conservée
  await controller.connect();
  const selA = deferred();
  const selB = deferred();
  pendingSelects.set("trk_sel_a", selA);
  pendingSelects.set("trk_sel_b", selB);
  const pSelA = controller.selectTrack({ trackRef: "trk_sel_a", title: "Sel A", channel: "Ch", availability: "candidate" });
  const pSelB = controller.selectTrack({ trackRef: "trk_sel_b", title: "Sel B", channel: "Ch", availability: "candidate" });
  selB.resolve({ status: "opened" });
  assert((await pSelB).ok === true, "sélection B réussie");
  selA.resolve({ status: "opened" });
  assert((await pSelA).dropped === true, "sélection A tardive ignorée");
  assert(controller.getSnapshot().selectedTrack.trackRef === "trk_sel_b", "la sélection affichée reste B");
  log.push("OK sélection concurrente tardive ignorée");

  // 7. Erreur signed_out purge immédiatement la session locale
  nextSearchShouldFail = "signed_out";
  res = await controller.search("expire");
  assert(res.ok === false && res.code === "signed_out", "erreur signed_out propagée");
  assert(controller.getSnapshot().connected === false, "session locale purgée sur signed_out");
  log.push("OK gestion d’erreur signed_out");

  const pendingLogin = deferred();
  const cancellable = createStudioController({
    connect: () => pendingLogin.promise,
    disconnect: async () => ({ status: "disconnected" }),
  });
  const login = cancellable.connect();
  assert(cancellable.getSnapshot().connecting, "annulation disponible pendant la connexion");
  assert((await cancellable.connect()).dropped === true, "pas de seconde connexion concurrente");
  await cancellable.disconnect();
  pendingLogin.resolve({ status: "connected" });
  assert((await login).dropped === true, "succès tardif après annulation ignoré");
  assert(!cancellable.getSnapshot().connected && !cancellable.getSnapshot().connecting, "état déconnecté");
  log.push("OK annulation de la connexion");

  // 8. Erreur offline à la connexion : message compréhensible sans fuite de fichier
  const offlineController = createStudioController({
    connect: () => Promise.reject("offline"),
    disconnect: async () => ({ status: "disconnected" }),
  });
  const offlineRes = await offlineController.connect();
  assert(offlineRes.ok === false && offlineRes.code === "offline", "erreur offline retournée");
  const offlineMsg = offlineController.getSnapshot().errorMessage;
  assert(
    offlineMsg.includes("OAuth Desktop") && !offlineMsg.includes("\\") && !offlineMsg.includes(".json"),
    "message offline explicite sans chemin ni contenu"
  );
  log.push("OK message offline OAuth Desktop");

  // Vérification qu'aucun champ inattendu n'est envoyé
  for (const call of calls) {
    const keys = Object.keys(call.payload).sort().join(",");
    if (call.command === "connect" || call.command === "disconnect" || call.command === "close_player") {
      assert(keys === "", "charge utile vide pour " + call.command);
    } else if (call.command === "search") {
      assert(keys === "query" || keys === "cursor,query", "champs fermés pour search");
    } else if (call.command === "select") {
      assert(keys === "trackRef", "champs fermés pour select");
    }
  }
  log.push("OK charges utiles IPC fermées");

  return log;
}

if (typeof document !== "undefined") {
  const out = document.getElementById("results");
  runSearchTests()
    .then((lines) => {
      if (out) {
        out.textContent = lines.join("\n") + "\nALL_SEARCH_TESTS_OK";
      }
    })
    .catch((err) => {
      if (out) {
        out.textContent = "FAIL: " + String(err);
      }
    });
}

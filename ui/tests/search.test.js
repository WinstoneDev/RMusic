/* Tests hors ligne du client IPC et du contrôleur de recherche, sans compte (T11, D25). */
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
  assert(normalizeErrorCode("blocked") === "blocked", "code connu préservé");
  assert(normalizeErrorCode("arbitrary-secret") === "internal", "code inconnu normalisé");

  const pendingSearches = new Map();
  const pendingSelects = new Map();
  let nextSearchShouldFail = null;

  const client = createStudioClient({
    async invoke(command, payload) {
      calls.push({ command, payload });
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
  assert(calls.length === 0, "aucun invoke émis pour les appels invalides");
  log.push("OK validation locale");

  // 3. Recherche immédiate sans connexion, sélection et fermeture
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
  log.push("OK recherche, sélection et fermeture");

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

  // 5. Page suivante ajoutée à la suite avec le curseur reçu
  const more = deferred();
  pendingSearches.set("fast-b", more);
  const promiseMore = controller.search("fast-b", "cur_1");
  more.resolve({
    items: [{ trackRef: "trk_b2", title: "Suite B", channel: "Ch B", availability: "candidate" }],
    next: null,
  });
  assert((await promiseMore).ok === true, "page suivante chargée");
  assert(calls.at(-1).payload.cursor === "cur_1", "curseur transmis");
  assert(
    controller.getSnapshot().searchResults.map((t) => t.trackRef).join() === "trk_b,trk_b2",
    "page suivante ajoutée aux résultats"
  );
  log.push("OK pagination de la recherche");

  // 6. Sélection concurrente : seule la dernière est conservée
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

  // 7. Une erreur est affichée sans effacer les résultats, puis la recherche refonctionne
  nextSearchShouldFail = "offline";
  res = await controller.search("coupure");
  assert(res.ok === false && res.code === "offline", "erreur offline propagée");
  const failed = controller.getSnapshot();
  assert(failed.busy === false && failed.errorMessage.length > 0, "erreur affichée, état libéré");
  res = await controller.search("retour");
  assert(res.ok === true && controller.getSnapshot().errorCode === null, "reprise après erreur");
  log.push("OK erreur réseau puis reprise");

  // Vérification qu'aucun champ inattendu n'est envoyé
  for (const call of calls) {
    const keys = Object.keys(call.payload).sort().join(",");
    if (call.command === "close_player") {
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

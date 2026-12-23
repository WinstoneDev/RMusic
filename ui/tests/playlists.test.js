/* Tests hors ligne des playlists paginées, préparation de file et passage manuel (T12). */
import { createStudioClient } from "../client.js";
import { createPlaylistsController } from "../playlists.js";
import { createSessionQueue } from "../queue.js";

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

export async function runPlaylistsTests() {
  const log = [];
  const pendingTracks = new Map();
  let failNextPlaylistsWith = null;

  const client = createStudioClient({
    async invoke(command, payload) {
      if (command === "playlists") {
        if (failNextPlaylistsWith) {
          const code = failNextPlaylistsWith;
          failNextPlaylistsWith = null;
          throw code;
        }
        if (!payload.cursor) {
          return {
            items: [{ playlistRef: "pl_1", title: "Liste A" }],
            next: "pl_cursor_2",
          };
        }
        if (payload.cursor === "pl_cursor_2") {
          return {
            items: [{ playlistRef: "pl_2", title: "Liste B" }],
            next: null,
          };
        }
      }
      if (command === "tracks") {
        const key = payload.playlistRef + ":" + (payload.cursor || "first");
        if (pendingTracks.has(key)) {
          return pendingTracks.get(key).promise;
        }
        if (payload.playlistRef === "pl_1" && !payload.cursor) {
          return {
            items: [
              { trackRef: "trk_1", title: "Titre 1", channel: "Artiste 1", availability: "candidate" },
              { trackRef: "trk_2", title: "Titre 2 (indispo)", channel: "Artiste 2", availability: "unavailable" },
            ],
            next: "trk_cursor_2",
          };
        }
        if (payload.playlistRef === "pl_1" && payload.cursor === "trk_cursor_2") {
          return {
            items: [
              { trackRef: "trk_1", title: "Titre 1", channel: "Artiste 1", availability: "candidate" },
              { trackRef: "trk_3", title: "Titre 3", channel: "Artiste 3", availability: "candidate" },
            ],
            next: null,
          };
        }
      }
      throw "invalid";
    },
  });

  const queue = createSessionQueue();
  const controller = createPlaylistsController(client, queue);

  // 1. Chargement paginé des playlists
  let res = await controller.loadPlaylists(null);
  assert(res.ok && res.items.length === 1 && res.next === "pl_cursor_2", "page 1 playlists");
  res = await controller.loadPlaylists(res.next);
  assert(res.ok && res.items.length === 2 && res.next === null, "page 2 playlists");
  log.push("OK pagination des playlists");

  // 2. Ouverture paginée d'une playlist avec doublon et piste indisponible
  res = await controller.openPlaylist("pl_1", null);
  assert(res.ok && res.items.length === 2 && res.next === "trk_cursor_2", "page 1 pistes");
  res = await controller.openPlaylist("pl_1", res.next);
  assert(res.ok && res.items.length === 4 && res.next === null, "page 2 pistes avec doublon");
  log.push("OK pagination des pistes et doublons");

  // 3. Préparation de la file (pistes indisponibles conservées et signalées, source intacte)
  const prep = controller.prepareQueueFromPlaylist({ replace: true });
  assert(prep.added === 4 && prep.unavailableCount === 1, "4 entrées dont 1 indisponible");
  const qBefore = queue.snapshot().entries;
  assert(qBefore[1].track.availability === "unavailable", "piste indisponible signalée dans la file");
  queue.moveUp(qBefore[3].entryId);
  assert(controller.getSnapshot().tracks[3].trackRef === "trk_3", "playlist source non altérée");
  log.push("OK préparation de la file et immutabilité de la source");

  // 4. Passage manuel au suivant (saute la piste indisponible mais ne la supprime pas)
  let step = controller.advanceManually();
  assert(step.ok && step.entry.track.trackRef === "trk_1", "1er passage manuel -> trk_1");
  // Après avoir déplacé trk_3 en position 3, trk_2 (indispo) est en position 1 et doit être sauté
  step = controller.advanceManually();
  assert(step.ok && step.entry.track.trackRef === "trk_3", "2e passage manuel saute l'indisponible -> trk_3");
  step = controller.advanceManually();
  assert(step.ok && step.entry.track.trackRef === "trk_1", "3e passage manuel -> doublon trk_1");
  step = controller.advanceManually();
  assert(!step.ok && step.code === "unavailable", "fin de file signalée sans boucle");
  log.push("OK passage manuel au suivant avec saut des indisponibles");

  // 5. Réponse tardive ignorée lors d'un changement de playlist
  const slowTracks = deferred();
  pendingTracks.set("pl_2:first", slowTracks);
  const pSlow = controller.openPlaylist("pl_2", null);
  controller.purge();
  slowTracks.resolve({
    items: [{ trackRef: "trk_ghost", title: "Fantôme", channel: "Ch", availability: "candidate" }],
    next: null,
  });
  const slowRes = await pSlow;
  assert(slowRes.dropped === true, "réponse tardive après purge ignorée");
  assert(controller.getSnapshot().playlists.length === 0, "playlists purgées");
  assert(controller.getSnapshot().tracks.length === 0, "pistes purgées");
  assert(queue.snapshot().entries.length === 0, "file purgée");
  log.push("OK purge complète à la déconnexion");

  // 6. Erreur signed_out sur loadPlaylists purge playlists, pistes et file sans frame muette
  await controller.loadPlaylists(null);
  controller.prepareQueueFromPlaylist({ replace: false });
  failNextPlaylistsWith = "signed_out";
  const expRes = await controller.loadPlaylists(null);
  assert(!expRes.ok && expRes.code === "signed_out", "erreur signed_out propagée");
  assert(controller.getSnapshot().errorCode === "signed_out", "code d'erreur conservé");
  assert(controller.getSnapshot().playlists.length === 0, "playlists purgées sur signed_out");
  assert(controller.getSnapshot().tracks.length === 0, "pistes purgées sur signed_out");
  assert(queue.snapshot().entries.length === 0, "file purgée sur signed_out");
  log.push("OK purge complète sur signed_out");

  return log;
}

if (typeof document !== "undefined") {
  const out = document.getElementById("results");
  runPlaylistsTests()
    .then((lines) => {
      if (out) {
        out.textContent = lines.join("\n") + "\nALL_PLAYLISTS_TESTS_OK";
      }
    })
    .catch((err) => {
      if (out) {
        out.textContent = "FAIL: " + String(err);
      }
    });
}

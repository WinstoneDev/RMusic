/* Tests hors ligne de la file de séance et du passage manuel (T12). */
import { createPlaylistsController } from "../playlists.js";
import { createSessionQueue } from "../queue.js";

function assert(cond, message) {
  if (!cond) {
    throw new Error("Échec d’assertion : " + message);
  }
}

export async function runPlaylistsTests() {
  const log = [];
  const queue = createSessionQueue();
  let changes = 0;
  const controller = createPlaylistsController(queue, () => {
    changes += 1;
  });
  const track = (n, availability = "candidate") => ({
    trackRef: "trk_" + n,
    title: "Titre " + n,
    channel: "Artiste " + n,
    availability,
  });
  for (const item of [track(1), track(2, "unavailable"), track(3), track(1)]) {
    queue.add(item);
  }

  // Passage manuel au suivant (saute la piste indisponible mais ne la supprime pas)
  let step = controller.advanceManually();
  assert(step.ok && step.entry.track.trackRef === "trk_1", "1er passage manuel -> trk_1");
  step = controller.advanceManually();
  assert(step.ok && step.entry.track.trackRef === "trk_3", "2e passage manuel saute l'indisponible -> trk_3");
  step = controller.advanceManually();
  assert(step.ok && step.entry.track.trackRef === "trk_1", "3e passage manuel -> doublon trk_1");
  step = controller.advanceManually();
  assert(!step.ok && step.code === "unavailable", "fin de file signalée sans boucle");
  log.push("OK passage manuel au suivant avec saut des indisponibles");

  assert(queue.snapshot().entries.length === 4, "l'indisponible reste dans la file");
  assert(changes === 3, "chaque passage réussi est notifié");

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

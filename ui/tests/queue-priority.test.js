/*
 * Test de régression hors ligne du bouton Suivant (`handleManualNext` dans `ui/app.js`).
 *
 * Vérifie depuis le Jalon 4 (0.2.2.0) que la file d'attente RMusic est
 * systématiquement prioritaire sur la commande `next` du fournisseur, et que
 * l'absence de titre suivant ou l'échec de sélection sont signalés honnêtement.
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const appPath = path.resolve(__dirname, "..", "app.js");
const source = fs.readFileSync(appPath, "utf8");

function assert(cond, message) {
  if (!cond) {
    throw new Error("Échec d’assertion : " + message);
  }
}

function extractHandleManualNext(code) {
  const start = code.indexOf("async function handleManualNext()");
  assert(start !== -1, "handleManualNext introuvable dans ui/app.js");
  const end = code.indexOf("\n  function renderQueue()", start);
  assert(end !== -1, "fin de handleManualNext introuvable dans ui/app.js");
  return code.slice(start, end);
}

async function runCase({ capabilitiesNext, candidate, selectOk = true }) {
  const calls = [];
  const liveStatus = { textContent: "" };
  const fnSource = extractHandleManualNext(source);
  const build = new Function(
    "uiState",
    "client",
    "playlists",
    "controller",
    "playback",
    "els",
    "applyPlaybackState",
    "ensurePolling",
    "renderQueue",
    `${fnSource}\nreturn handleManualNext;`
  );
  const fn = build(
    {
      playback: { capabilities: { next: capabilitiesNext } },
      localTrack: null,
      localOriginLabel: "",
    },
    {
      async playerControl(action) {
        calls.push({ kind: "provider_control", action });
        return { status: "playing", capabilities: { next: capabilitiesNext } };
      },
      async playerState() {
        return { status: "playing", capabilities: { next: capabilitiesNext } };
      },
    },
    {
      peekNextCandidate() {
        return candidate;
      },
      markEntryCurrent(id) {
        calls.push({ kind: "queue_mark", id });
      },
    },
    {
      async selectTrack(track) {
        calls.push({ kind: "select_track", trackRef: track.trackRef });
        return selectOk ? { ok: true } : { ok: false, code: "player" };
      },
    },
    null,
    { liveStatus },
    () => {},
    () => {},
    () => {}
  );
  await fn();
  return { calls, liveStatus: liveStatus.textContent };
}

export async function runQueuePriorityTests() {
  const queueEntry = { entryId: "entry_b", track: { trackRef: "trk_B", title: "B" } };

  // 1. Même si capabilities.next === true, la file RMusic gagne.
  const withProviderNext = await runCase({ capabilitiesNext: true, candidate: queueEntry });
  assert(
    !withProviderNext.calls.some((c) => c.kind === "provider_control"),
    "avec capabilities.next=true, le fournisseur ne doit pas court-circuiter la file RMusic"
  );
  assert(
    withProviderNext.calls.some((c) => c.kind === "select_track" && c.trackRef === "trk_B"),
    "avec capabilities.next=true, la file RMusic (trk_B) doit être sélectionnée"
  );
  assert(
    withProviderNext.calls.some((c) => c.kind === "queue_mark" && c.id === "entry_b"),
    "avec capabilities.next=true, entry_b doit être marquée courante"
  );

  // 2. File vide : aucun saut aléatoire vers le fournisseur.
  const emptyQueue = await runCase({ capabilitiesNext: true, candidate: null });
  assert(emptyQueue.calls.length === 0, "file vide : aucune commande envoyée");
  assert(emptyQueue.liveStatus.includes("Aucun titre"), "file vide : message explicite");

  // 3. Échec de sélection : la file n'avance pas.
  const failedSelect = await runCase({
    capabilitiesNext: true,
    candidate: queueEntry,
    selectOk: false,
  });
  assert(
    !failedSelect.calls.some((c) => c.kind === "queue_mark"),
    "échec de sélection : la file ne doit pas avancer"
  );
  assert(failedSelect.liveStatus.includes("Impossible"), "échec de sélection : message explicite");

  console.log("OK queue priority enforced (provider next bypassed, empty & failure handled)");
  console.log("ALL_QUEUE_PRIORITY_REGRESSION_TESTS_OK");
}

if (process.argv[1] && process.argv[1].endsWith("queue-priority.test.js")) {
  runQueuePriorityTests().catch((err) => {
    console.error("FAIL:", err);
    process.exit(1);
  });
}

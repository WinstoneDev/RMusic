/*
 * Test de régression hors ligne du bouton Suivant (`handleManualNext` dans `ui/app.js`).
 *
 * Reproduit le défaut identifié lors de l'audit de 0.1.8.1 :
 * tant que `capabilities.next === true`, `handleManualNext()` délègue au
 * fournisseur et retourne immédiatement sans consulter la file RMusic.
 *
 * Au Jalon 4 (0.2.2.0), la file RMusic deviendra prioritaire et l'assertion
 * ci-dessous devra être inversée pour exiger `selectedRef === "trk_B"`.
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

async function runCase(capabilitiesNext) {
  const calls = [];
  const fnSource = extractHandleManualNext(source);
  const build = new Function(
    "uiState",
    "client",
    "playlists",
    "controller",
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
        return { entryId: "entry_b", track: { trackRef: "trk_B", title: "B" } };
      },
      markEntryCurrent(id) {
        calls.push({ kind: "queue_mark", id });
      },
    },
    {
      async selectTrack(track) {
        calls.push({ kind: "select_track", trackRef: track.trackRef });
        return { ok: true };
      },
    },
    { liveStatus: { textContent: "" } },
    () => {},
    () => {},
    () => {}
  );
  await fn();
  return calls;
}

async function main() {
  const withProviderNext = await runCase(true);
  assert(
    withProviderNext.some((c) => c.kind === "provider_control" && c.action === "next"),
    "avec capabilities.next=true, le fournisseur est appelé"
  );
  assert(
    !withProviderNext.some((c) => c.kind === "select_track" && c.trackRef === "trk_B"),
    "KNOWN_BUG_JALON_4: avec capabilities.next=true, la file RMusic (trk_B) est actuellement ignorée"
  );

  const withoutProviderNext = await runCase(false);
  assert(
    withoutProviderNext.some((c) => c.kind === "select_track" && c.trackRef === "trk_B"),
    "avec capabilities.next=false, la file RMusic (trk_B) est sélectionnée"
  );
  assert(
    withoutProviderNext.some((c) => c.kind === "queue_mark" && c.id === "entry_b"),
    "avec capabilities.next=false, la file est mise à jour sur entry_b"
  );

  console.log("OK regression handleManualNext (known bug reproduced for Jalon 4)");
  console.log("ALL_QUEUE_PRIORITY_REGRESSION_TESTS_OK");
}

main().catch((err) => {
  console.error("FAIL:", err);
  process.exit(1);
});

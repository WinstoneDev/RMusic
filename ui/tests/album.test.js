import assert from "node:assert/strict";
import { sortAlbumTracks } from "../album.js";

export async function runAlbumTests() {
  const input = [
    { title: "Bêta", discNumber: 2, trackNumber: 1 },
    { title: "Gamma", discNumber: 1, trackNumber: 2 },
    { title: "Alpha", discNumber: 1, trackNumber: 1 },
    { title: "Delta", discNumber: 2, trackNumber: 2, availability: "unavailable" },
  ];
  const sorted = sortAlbumTracks(input);
  assert.deepEqual(
    sorted.map((t) => t.title),
    ["Alpha", "Gamma", "Bêta", "Delta"]
  );
  assert.equal(sorted[3].availability, "unavailable");

  // Préserve l'ordre initial si aucun numéro de piste n'est présent
  const unnumbered = [{ title: "Z" }, { title: "A" }];
  assert.deepEqual(
    sortAlbumTracks(unnumbered).map((t) => t.title),
    ["Z", "A"]
  );

  console.log("OK album tests (multi-disc ordering, unavailable preserved, fallback order)");
}

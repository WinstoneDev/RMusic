/* Tests hors ligne de ui/recommendations.js (reproductibilité, diversité, rejet, reset). */
import assert from "node:assert/strict";
import {
  computeIndependentRecommendations,
  createEmptyPreferences,
} from "../recommendations.js";

export async function runRecommendationsTests() {
  const catalog = [
    { id: "t1", title: "Alpha", artist: "ArtA", genre: "Rock", mood: "Focus", novelty: 0.2 },
    { id: "t2", title: "Bêta", artist: "ArtA", genre: "Rock", mood: "Focus", novelty: 0.4 },
    { id: "t3", title: "Gamma", artist: "ArtA", genre: "Rock", mood: "Focus", novelty: 0.9 },
    { id: "t4", title: "Delta", artist: "ArtB", genre: "Rock", mood: "Calm", novelty: 0.5 },
    { id: "t5", title: "Epsilon", artist: "ArtC", genre: "Jazz", mood: "Calm", novelty: 0.7 },
    { id: "t6", title: "Hidden", artist: "ArtB", genre: "Rock", mood: "Focus", novelty: 1.0 },
  ];

  const prefs = { genres: ["Rock"], artists: ["ArtA"], moods: ["Focus"], hiddenIds: ["t6"] };
  const r1 = computeIndependentRecommendations(catalog, prefs, { seed: "2026-12-24", limit: 10 });
  const r2 = computeIndependentRecommendations(catalog, prefs, { seed: "2026-12-24", limit: 10 });

  // R24 : même graine et préférences => même ordre exactement
  assert.deepEqual(
    r1.map((x) => x.id),
    r2.map((x) => x.id)
  );
  // Masqué exclu
  assert.equal(r1.some((x) => x.id === "t6"), false);
  // Diversité : au plus 2 titres de ArtA
  assert.equal(r1.filter((x) => x.artist === "ArtA").length, 2);
  // Raison explicable
  assert.ok(r1[0].reason.includes("Genre choisi"));

  // R25 : réinitialisation sans résidu
  const reset = computeIndependentRecommendations(catalog, createEmptyPreferences(), {
    seed: "2026-12-24",
    limit: 10,
  });
  assert.ok(reset.every((x) => x.reason === "Sélection éditoriale"));

  console.log("OK independent recommendations tests (seed, diversity, hide, reason, reset)");
  console.log("ALL_RECOMMENDATIONS_TESTS_OK");
}

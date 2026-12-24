/* Tests hors ligne de ui/artist_credits.js (Topic, noms composés, feats, homonymes). */
import assert from "node:assert/strict";
import {
  exactArtistMatch,
  parseArtistCredits,
  stripTrailingTopic,
} from "../artist_credits.js";

export async function runArtistCreditsTests() {
  // R01 : `- Topic` retiré uniquement en fin de chaîne autonome
  assert.equal(stripTrailingTopic("Alta - Topic"), "Alta");
  assert.equal(stripTrailingTopic("Alta   -   TOPIC "), "Alta");
  assert.equal(stripTrailingTopic("Topic Radio"), "Topic Radio");
  assert.equal(stripTrailingTopic("My Topic Band - Topic"), "My Topic Band");
  assert.equal(stripTrailingTopic("Foo-Topic"), "Foo-Topic");

  // R02 : noms composés et caractères internationaux inchangés
  for (const name of [
    "AC/DC",
    "Jay-Z",
    "A-ha",
    "Earth, Wind & Fire",
    "Florence + The Machine",
    "Tyler, The Creator",
    "宇多田ヒカル",
    "Björk",
  ]) {
    const res = parseArtistCredits(name, "Horizon");
    assert.equal(res.credits.length, 1, "Ne doit pas découper " + name);
    assert.equal(res.credits[0].name, name);
    assert.equal(res.credits[0].role, "primary");
  }

  // R03 : deux feats distincts
  const feat = parseArtistCredits("Alta - Topic", "Horizon (feat. Lyra, Orion)");
  assert.equal(feat.title, "Horizon");
  assert.deepEqual(
    feat.credits.map((c) => [c.name, c.role]),
    [
      ["Alta", "primary"],
      ["Lyra", "featured"],
      ["Orion", "featured"],
    ]
  );

  // R04 : correspondance exacte évitant les collisions par sous-chaîne
  assert.equal(exactArtistMatch({ artist: "Al", title: "Track" }, "Alta"), false);
  assert.equal(exactArtistMatch({ artist: "Alta - Topic", title: "Horizon (feat. Lyra)" }, "Lyra"), true);
  assert.equal(exactArtistMatch({ artist: "Alta - Topic", title: "Horizon (feat. Lyra)" }, "Alta"), true);

  console.log("OK artist credits tests (Topic, compound, unicode, feats, exact match)");
  console.log("ALL_ARTIST_CREDITS_TESTS_OK");
}

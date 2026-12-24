/* Tests hors ligne de ui/lyrics_parser.js (fixtures neutres Alpha / Bêta / Gamma). */
import assert from "node:assert/strict";
import { parseLyricsDocument } from "../lyrics_parser.js";

export async function runLyricsParserTests() {
  // R31 : texte simple sans horodatage inventé
  const plain = parseLyricsDocument("Alpha\nBêta\nGamma");
  assert.equal(plain.format, "plain");
  assert.equal(plain.lines.length, 3);
  assert.equal(plain.lines[0].timeMs, null);

  // R32 : LRC avec décalage et plusieurs horodatages
  const lrc = parseLyricsDocument("[offset:1000]\n[00:10.00][00:40.00]Alpha\n[00:20.00]Bêta");
  assert.equal(lrc.format, "lrc");
  assert.equal(lrc.lines.length, 3);
  assert.equal(lrc.lines[0].timeMs, 9000);
  assert.equal(lrc.lines[1].timeMs, 19000);
  assert.equal(lrc.lines[2].timeMs, 39000);

  // R33a : Enhanced LRC (mots horodatés)
  const elrc = parseLyricsDocument("[00:05.00]<00:05.00>Alpha <00:05.50>Bêta <00:06.10>Gamma");
  assert.equal(elrc.format, "enhanced_lrc");
  assert.equal(elrc.lines[0].words.length, 3);
  assert.equal(elrc.lines[0].words[1].text, "Bêta");
  assert.equal(elrc.lines[0].words[1].timeMs, 5500);

  // R33b : TTML avec mots et duos (agent/voix)
  const ttml = `<tt><body><div>
    <p begin="00:00:02.000" end="00:00:04.000" ttm:agent="v1"><span begin="00:00:02.000" end="00:00:03.000">Alpha</span> <span begin="00:00:03.000" end="00:00:04.000">Bêta</span></p>
    <p begin="00:00:04.500" end="00:00:06.000" ttm:agent="v2">Gamma</p>
  </div></body></tt>`;
  const parsedTtml = parseLyricsDocument(ttml);
  assert.equal(parsedTtml.format, "ttml_word");
  assert.equal(parsedTtml.lines.length, 2);
  assert.equal(parsedTtml.lines[0].voice, "v1");
  assert.equal(parsedTtml.lines[0].words.length, 2);
  assert.equal(parsedTtml.lines[1].voice, "v2");
  assert.equal(parsedTtml.lines[1].text, "Gamma");

  console.log("OK lyrics parser tests (plain, LRC offset/multi, Enhanced LRC, TTML duets)");
  console.log("ALL_LYRICS_PARSER_TESTS_OK");
}

import assert from "node:assert/strict";
import { createStudioClient } from "../client.js";

export async function runClientYoutubeTests() {
  const calls = [];
  const client = createStudioClient({
    invoke: async (cmd, payload) => {
      calls.push({ cmd, payload });
      if (cmd === "music_trends") {
        return {
          items: [
            {
              trackRef: "trk_1_9",
              title: "Gamma",
              channel: "Orion",
              availability: "candidate",
              thumbnail: "https://evil.example/a.png",
            },
          ],
          next: null,
        };
      }
      if (cmd === "open_official_link") {
        return { status: "opened" };
      }
      throw new Error("unexpected:" + cmd);
    },
  });

  const trends = await client.musicTrends("fr");
  assert.equal(trends.items.length, 1);
  assert.equal(trends.items[0].thumbnail, undefined);
  assert.equal(calls.find((c) => c.cmd === "music_trends").payload.regionCode, "FR");

  await assert.rejects(() => client.musicTrends("FRANCE"));
  await assert.rejects(() => client.musicTrends("1A"));

  // Official link fallback validates trackRef and never passes raw URLs
  const opened = await client.openOfficialLink("trk_1_1");
  assert.deepEqual(opened, { status: "opened" });
  await assert.rejects(() => client.openOfficialLink("https://evil.test"));

  // Aucune commande liée à un compte n'est exposée à l'interface
  for (const name of ["connect", "restoreSession", "disconnect", "playlists", "likedVideos", "subscriptions"]) {
    assert.equal(client[name], undefined);
  }

  console.log("OK client YouTube (tendances, lien officiel, aucune commande de compte)");
}

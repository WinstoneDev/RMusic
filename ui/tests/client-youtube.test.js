import assert from "node:assert/strict";
import { createStudioClient } from "../client.js";

export async function runClientYoutubeTests() {
  const calls = [];
  const client = createStudioClient({
    invoke: async (cmd, payload) => {
      calls.push({ cmd, payload });
      if (cmd === "liked_videos") {
        return {
          items: [
            {
              trackRef: "trk_1_1",
              title: "Alpha",
              channel: "Alta - Topic",
              availability: "candidate",
            },
          ],
          next: "cur_1_2",
        };
      }
      if (cmd === "subscriptions") {
        return {
          items: [
            {
              channelRef: "pl_1_1",
              title: "Lyra",
              thumbnail: "https://evil.example/a.png",
            },
          ],
          next: null,
        };
      }
      if (cmd === "music_trends") {
        return {
          items: [
            {
              trackRef: "trk_1_9",
              title: "Gamma",
              channel: "Orion",
              availability: "candidate",
            },
          ],
          next: null,
        };
      }
      if (cmd === "track_rating") {
        return {
          trackRef: "trk_1_1",
          rating: "like",
          canWrite: false,
        };
      }
      if (cmd === "set_track_rating") {
        return {
          trackRef: payload.trackRef,
          rating: payload.rating,
          canWrite: true,
        };
      }
      if (cmd === "open_official_link") {
        return { status: "opened" };
      }
      throw new Error("unexpected:" + cmd);
    },
  });

  const liked = await client.likedVideos();
  assert.equal(liked.items.length, 1);
  assert.equal(liked.next, "cur_1_2");

  const subs = await client.subscriptions();
  assert.equal(subs.items.length, 1);
  assert.equal(subs.items[0].channelRef, "pl_1_1");
  assert.equal(subs.items[0].thumbnail, undefined);

  const trends = await client.musicTrends("fr");
  assert.equal(trends.items.length, 1);
  assert.equal(calls.find((c) => c.cmd === "music_trends").payload.regionCode, "FR");

  await assert.rejects(() => client.musicTrends("FRANCE"));
  await assert.rejects(() => client.musicTrends("1A"));

  const rating = await client.trackRating("trk_1_1");
  assert.deepEqual(rating, { trackRef: "trk_1_1", rating: "like", canWrite: false });

  // Stale/mismatched trackRef falls back safely to unknown/read-only
  const mismatched = await client.trackRating("trk_1_999");
  assert.deepEqual(mismatched, { trackRef: "trk_1_999", rating: "unknown", canWrite: false });

  // Write rating strictly allows only "like" or "none" (never "dislike")
  const rated = await client.setTrackRating("trk_1_1", "like");
  assert.deepEqual(rated, { trackRef: "trk_1_1", rating: "like", canWrite: true });
  const unrated = await client.setTrackRating("trk_1_1", "none");
  assert.deepEqual(unrated, { trackRef: "trk_1_1", rating: "none", canWrite: true });
  await assert.rejects(() => client.setTrackRating("trk_1_1", "dislike"));
  await assert.rejects(() => client.setTrackRating("https://evil.test", "like"));

  // Official link fallback validates trackRef and never passes raw URLs
  const opened = await client.openOfficialLink("trk_1_1");
  assert.deepEqual(opened, { status: "opened" });
  await assert.rejects(() => client.openOfficialLink("https://evil.test"));

  console.log("OK client YouTube library & rating tests (liked, subs, trends, rating, official link, sanitize)");
}

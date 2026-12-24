/* Tests hors ligne de ui/history-nav.js (navigation précédent/suivant, méta scroll/filtre, troncature). */
import assert from "node:assert/strict";
import { createNavHistory } from "../history-nav.js";

export async function runHistoryNavTests() {
  const nav = createNavHistory({ source: "home", scrollTop: 0 });
  assert.equal(nav.canBack(), false);
  assert.equal(nav.canForward(), false);

  nav.updateCurrentMeta({ scrollTop: 180 });
  nav.push({ source: "history", historyTab: "favorites", libraryFilter: "rock" });
  assert.equal(nav.canBack(), true);
  assert.equal(nav.canForward(), false);

  // Déduplication consécutive sur la même vue
  nav.push({ source: "history", historyTab: "favorites", libraryFilter: "rock" });
  nav.updateCurrentMeta({ scrollTop: 90, libraryFilter: "jazz" });

  // Navigation vers une playlist personnelle
  nav.push({ source: "history", historyTab: "playlists", activePersonalPlaylistId: "pl_1" });
  assert.equal(nav.canBack(), true);

  const back1 = nav.back();
  assert.equal(back1.historyTab, "favorites");
  assert.equal(back1.libraryFilter, "jazz");
  assert.equal(back1.scrollTop, 90);
  assert.equal(nav.canForward(), true);

  const back2 = nav.back();
  assert.equal(back2.source, "home");
  assert.equal(back2.scrollTop, 180);
  assert.equal(nav.canBack(), false);

  const fwd = nav.forward();
  assert.equal(fwd.historyTab, "favorites");

  // Push coupe la branche forward
  nav.push({ source: "settings" });
  assert.equal(nav.canForward(), false);
  assert.equal(nav.current().source, "settings");

  console.log("OK nav history tests (push, dedup, back/forward, scroll, filter, truncate)");
  console.log("ALL_NAV_HISTORY_TESTS_OK");
}

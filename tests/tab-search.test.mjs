import test from "node:test";
import assert from "node:assert/strict";
import {
  filterClosedTabs,
  filterOpenTabs,
  formatRelativeTime,
  formatTabDomain,
  normalizeTabSearchPosition,
} from "../src/lib/services/tab-search.js";

test("filterOpenTabs scopes to active workspace, filters by title or url, and sorts active/recent first", () => {
  const tabs = [
    { id: "1", title: "Old tab", url: "https://example.com", workspace_id: "ws-1", is_active: false, is_hibernated: false, last_active_epoch: 100 },
    { id: "2", title: "Other workspace", url: "https://example.com/other", workspace_id: "ws-2", is_active: false, is_hibernated: false, last_active_epoch: 500 },
    { id: "3", title: "Recent tab", url: "https://github.com/spark", workspace_id: "ws-1", is_active: false, is_hibernated: false, last_active_epoch: 300 },
    { id: "4", title: "Active tab", url: "spark://newtab", workspace_id: "ws-1", is_active: true, is_hibernated: false, last_active_epoch: 200 },
  ];

  assert.deepEqual(
    filterOpenTabs(tabs, "", "ws-1").map(tab => tab.id),
    ["4", "3", "1"],
  );
  assert.deepEqual(
    filterOpenTabs(tabs, "GITHUB", "ws-1").map(tab => tab.id),
    ["3"],
  );
  assert.deepEqual(
    filterOpenTabs(tabs, "example", "ws-1").map(tab => tab.id),
    ["1"],
  );
});

test("filterClosedTabs scopes to active workspace and orders newest first", () => {
  const closed = [
    { id: 1, title: "YouTube Video", url: "https://www.youtube.com/watch?v=1", workspace_id: "ws-1", workspace_name: "Main", position: 0, is_pinned: false, closed_at: 1000 },
    { id: 2, title: "Work Doc", url: "https://docs.example.com", workspace_id: "ws-2", workspace_name: "Work", position: 0, is_pinned: false, closed_at: 3000 },
    { id: 3, title: "ChatGPT", url: "https://chatgpt.com", workspace_id: "ws-1", workspace_name: "Main", position: 1, is_pinned: false, closed_at: 2000 },
  ];

  assert.deepEqual(
    filterClosedTabs(closed, "", "ws-1").map(row => row.id),
    [3, 1],
  );
  assert.deepEqual(
    filterClosedTabs(closed, "youtube", "ws-1").map(row => row.id),
    [1],
  );
});

test("formatTabDomain handles http, https, spark:// and invalid urls", () => {
  assert.equal(formatTabDomain("https://www.youtube.com/watch?v=abc"), "www.youtube.com");
  assert.equal(formatTabDomain("spark://newtab"), "spark://newtab");
  assert.equal(formatTabDomain("not-a-url"), "not-a-url");
  assert.equal(formatTabDomain(""), "");
});

test("formatRelativeTime returns localized relative times and empty for missing epoch", () => {
  assert.equal(formatRelativeTime(undefined, 1000, "en"), "");
  assert.match(formatRelativeTime(994, 1000, "en"), /6 seconds ago/);
  assert.match(formatRelativeTime(1000 - 86400, 1000, "en"), /yesterday|1 day ago/i);
  assert.match(formatRelativeTime(994, 1000, "pt-BR"), /6 segundos/i);
});

test("normalizeTabSearchPosition defaults to right and accepts left/right", () => {
  assert.equal(normalizeTabSearchPosition(null), "right");
  assert.equal(normalizeTabSearchPosition(undefined), "right");
  assert.equal(normalizeTabSearchPosition("invalid"), "right");
  assert.equal(normalizeTabSearchPosition("right"), "right");
  assert.equal(normalizeTabSearchPosition("left"), "left");
});

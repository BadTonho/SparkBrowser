import { combineCommands } from "../src/lib/services/command-ranking.js";
import test from "node:test";
import assert from "node:assert/strict";
import { looksNumeric, matchScore, parseChange } from "../src/lib/services/command-intent.js";

test("command search ranks names, translated aliases, prefixes and descriptions", () => {
  const score = q => matchScore(q, "Sombras das janelas", "window shadows", "vídeo flutuante");
  assert.ok(score("JANELAS sombras") > score("window"));
  assert.ok(score("shadows") > score("shad"));
  assert.ok(score("shad") > score("video"));
  assert.equal(score("vídeo outra"), -1);
  assert.equal(score(""), 0);
});

test("only unambiguous complete values can write a preference", () => {
  const parse = q => parseChange(q, ["sombras", "window shadows"], [
    {label:"On",aliases:["ativar","turn on"]}, {label:"Off",aliases:["desativar","turn off"]},
  ]);
  assert.deepEqual(parse("desativar SOMBRAS"), {index:1});
  assert.deepEqual(parse("sombras ativar"), {index:0});
  assert.deepEqual(parse("turn off the window shadows"), {index:1});
  for (const q of ["sombras", "desativar som", "ativar desativar sombras", "sombras on now", "https://example.org/sombras"]) {
    assert.equal(parse(q), null, q);
  }
});

test("numeric commands accept the relevant unit without coercing arbitrary input", () => {
  const zoom = q => parseChange(q, ["zoom"], [], "%");
  assert.deepEqual(zoom("zoom 125%"), {number:125});
  assert.deepEqual(zoom("zoom 125 %"), {number:125});
  assert.deepEqual(parseChange("desfoque 15", ["desfoque"], [], "px"), {number:15});
  assert.deepEqual(parseChange("15px desfoque", ["desfoque"], [], "px"), {number:15});
  for (const q of ["zoom -1","zoom 1.5","zoom 1,5","zoom 12px","zoom 10 20","zoom +10","zoom 1e2"]) {
    assert.equal(zoom(q),null,q);
    assert.ok(looksNumeric(q, ["zoom"]));
  }
});

test("a direct command stays first without crowding out navigation or the complete list", () => {
  const ranked = Array.from({length:10}, (_, i) => ({id:"result-"+i}));
  ranked.push({id:"open-new-tab"},{id:"navigate-current"});
  const rows = [{id:"pref-theme-mode",score:120},{id:"pref-other",score:35},{id:"browse-matches"}];
  const ids = combineCommands(ranked,rows,"tema claro").map(item => item.id);
  assert.equal(ids.length,12);
  assert.equal(ids[0],"pref-theme-mode");
  assert.deepEqual(ids.slice(-3), ["browse-matches","open-new-tab","navigate-current"]);
});

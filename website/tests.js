import test from "node:test";
import assert from "node:assert/strict";
import { normalize, releases, check } from "./data.js";
const asset = (name) => ({
  name,
  state: "uploaded",
  download_count: 10,
  size: 123,
  browser_download_url: releases + "/download/v1/" + name,
});
const good = asset("ZBrowser-1.0-windows-x64.zip");
const stable = {
  tag_name: "v1",
  published_at: "2025-01-01",
  assets: [],
  prerelease: false,
};
test("latest published beta, skip drafts and non-Windows assets", () => {
  const beta = {
    ...stable,
    tag_name: "v2",
    prerelease: true,
    published_at: "2025-03-01",
    assets: [
      ...[
        "Source code.zip",
        "ZBrowser-1.0-windows-arm64.zip",
        good.name + ".sig",
        "ZBrowser-1.0-source-windows-x64.zip",
      ].map(asset),
      good,
    ],
  };
  const data = normalize(0, [
    stable,
    { ...beta, draft: true, published_at: "2025-04-01" },
    beta,
  ]);
  assert.equal(data.rows.length, 2);
  assert.equal(data.rows[0].file.name, good.name);
  assert.equal(data.rows[0].beta, true);
  assert.equal(data.rows[1].file, null);
});
test("untrusted links and invalid snapshots", () => {
  assert.equal(
    normalize(1, [
      {
        ...stable,
        assets: [{ ...good, browser_download_url: "javascript:void(0)" }],
      },
    ]).rows[0].file,
    null,
  );
  assert.throws(() => check({ rows: [] }));
  assert.deepEqual(normalize(0, []).rows, []);
});

import { releaseBody } from "./release-notes.js";
import snapshot from "./public/releases.json" with { type: "json" };

test("English notes cover the release snapshot and keep the original bullets", () => {
  for (const row of snapshot.rows) {
    const english = releaseBody(row, true);
    assert.doesNotMatch(english, /[а-яё]/i);
    assert.equal(english.match(/^- /gm)?.length, row.body.match(/^- /gm)?.length);
    assert.equal(releaseBody(row, false), row.body);
  }
});

test("future releases can include both languages or just the original", () => {
  const row = { tag: "v1", body: "Изменения\r\n<!-- EN -->\r\nChanges" };
  assert.equal(releaseBody(row, false).trim(), "Изменения");
  assert.equal(releaseBody(row, true), "Changes");
  assert.equal(releaseBody({ ...row, body: "Fixes" }, true), "Fixes");
  assert.match(releaseBody({ ...row, body: "Исправления" }, true), /GitHub Releases/);
});

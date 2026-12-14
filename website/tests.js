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

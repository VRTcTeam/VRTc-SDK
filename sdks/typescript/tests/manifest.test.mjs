import assert from "node:assert/strict";
import test from "node:test";
import {
  createRegistryManifest,
  parseAndVerifyRegistryManifest,
  serializeRegistryManifest
} from "../dist/manifest.js";

const snapshot = new TextEncoder().encode(
  "Address Block,Name,Destination,Globally Reachable,Forwardable,Reserved-by-Protocol\n" +
  "192.0.0.0/24,Example,False,False,False,False\n"
);
const digest = "9a7ec236aa517f43e4bb555f7f2c8139055df3abdbc77cdf3d69e375426bd632";
const fixture =
  `{"registry":"ipv4","schema_version":1,"sha256":"${digest}","size_bytes":128}\n`;

test("writer matches the shared IPv4 fixture byte-for-byte", async () => {
  const manifest = await createRegistryManifest("ipv4", snapshot);
  assert.equal(serializeRegistryManifest(manifest), fixture);
});

test("consumer verifies the shared IPv4 fixture", async () => {
  const manifest = await parseAndVerifyRegistryManifest(fixture, "ipv4", snapshot);
  assert.equal(manifest.sha256, digest);
  assert.equal(manifest.size_bytes, 128);
});

test("rejects duplicate names in nested objects before unknown-field validation", async () => {
  const input = `{"registry":"ipv4","schema_version":1,"sha256":"${digest}","size_bytes":128,"metadata":{"source":"a","source":"b"}}`;
  await assert.rejects(
    parseAndVerifyRegistryManifest(input, "ipv4", snapshot),
    /duplicate JSON object member: source/
  );
});

test("rejects escaped-equivalent member names", async () => {
  const input = `{"registry":"ipv4","\\u0072egistry":"ipv4","schema_version":1,"sha256":"${digest}","size_bytes":128}`;
  await assert.rejects(
    parseAndVerifyRegistryManifest(input, "ipv4", snapshot),
    /duplicate JSON object member: registry/
  );
});

test("rejects trailing JSON data", async () => {
  await assert.rejects(
    parseAndVerifyRegistryManifest(fixture + "{}", "ipv4", snapshot),
    SyntaxError
  );
});

test("rejects registry and fingerprint mismatches", async () => {
  await assert.rejects(parseAndVerifyRegistryManifest(fixture, "ipv6", snapshot), /registry family/);
  await assert.rejects(
    parseAndVerifyRegistryManifest(fixture, "ipv4", new TextEncoder().encode("different")),
    /fingerprint or byte length/
  );
});


test("accepts the maximum cross-language safe integer byte length", () => {
  assert.doesNotThrow(() => serializeRegistryManifest({
    registry: "ipv4",
    schema_version: 1,
    sha256: digest,
    size_bytes: Number.MAX_SAFE_INTEGER
  }));
});

test("rejects a byte length above the cross-language safe integer limit", () => {
  assert.throws(() => serializeRegistryManifest({
    registry: "ipv4",
    schema_version: 1,
    sha256: digest,
    size_bytes: Number.MAX_SAFE_INTEGER + 1
  }), /safe integer/);
});

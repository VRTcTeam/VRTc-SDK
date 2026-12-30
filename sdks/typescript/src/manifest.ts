/** Offline version 1 registry manifest codec shared with the Rust implementation. */

export interface RegistryManifest {
  registry: "ipv4" | "ipv6";
  schema_version: 1;
  sha256: string;
  size_bytes: number;
}

const MANIFEST_KEYS = ["registry", "schema_version", "sha256", "size_bytes"] as const;

function validateRegistry(registry: string): asserts registry is RegistryManifest["registry"] {
  if (registry !== "ipv4" && registry !== "ipv6") {
    throw new TypeError("registry must be ipv4 or ipv6");
  }
}

function validateManifest(value: unknown): RegistryManifest {
  if (value === null || typeof value !== "object" || Array.isArray(value)) {
    throw new TypeError("manifest must be a JSON object");
  }

  const record = value as Record<string, unknown>;
  const keys = Object.keys(record);
  for (const key of keys) {
    if (!(MANIFEST_KEYS as readonly string[]).includes(key)) {
      throw new TypeError(`unknown manifest field: ${key}`);
    }
  }
  for (const key of MANIFEST_KEYS) {
    if (!Object.hasOwn(record, key)) {
      throw new TypeError(`missing manifest field: ${key}`);
    }
  }

  if (typeof record.registry !== "string") {
    throw new TypeError("registry must be ipv4 or ipv6");
  }
  validateRegistry(record.registry);
  if (record.schema_version !== 1) {
    throw new TypeError("unsupported manifest schema_version");
  }
  if (typeof record.sha256 !== "string" || !/^[0-9a-f]{64}$/.test(record.sha256)) {
    throw new TypeError("sha256 must be 64 lowercase hexadecimal characters");
  }
  if (
    typeof record.size_bytes !== "number" ||
    !Number.isSafeInteger(record.size_bytes) ||
    record.size_bytes < 0
  ) {
    throw new TypeError("size_bytes must be a non-negative safe integer");
  }

  return {
    registry: record.registry,
    schema_version: 1,
    sha256: record.sha256,
    size_bytes: record.size_bytes
  };
}

/**
 * Scan already-syntax-validated JSON and reject duplicate object names.
 * Names are decoded before comparison, so escaped-equivalent names collide.
 */
function rejectDuplicateObjectMembers(source: string): void {
  let offset = 0;

  const skipWhitespace = (): void => {
    while (offset < source.length && /[\u0009\u000a\u000d\u0020]/.test(source[offset]!)) {
      offset += 1;
    }
  };

  const readString = (): string => {
    const start = offset;
    offset += 1;
    while (offset < source.length) {
      const character = source[offset]!;
      if (character === "\\") {
        offset += 2;
      } else if (character === '"') {
        offset += 1;
        return JSON.parse(source.slice(start, offset)) as string;
      } else {
        offset += 1;
      }
    }
    throw new SyntaxError("unterminated JSON string");
  };

  const readValue = (): void => {
    skipWhitespace();
    const character = source[offset];
    if (character === '"') {
      readString();
      return;
    }
    if (character === "{") {
      readObject();
      return;
    }
    if (character === "[") {
      readArray();
      return;
    }
    while (
      offset < source.length &&
      !/[\u0009\u000a\u000d\u0020,\]}]/.test(source[offset]!)
    ) {
      offset += 1;
    }
  };

  const readObject = (): void => {
    offset += 1;
    skipWhitespace();
    if (source[offset] === "}") {
      offset += 1;
      return;
    }
    const names = new Set<string>();
    while (offset < source.length) {
      skipWhitespace();
      const name = readString();
      if (names.has(name)) {
        throw new TypeError(`duplicate JSON object member: ${name}`);
      }
      names.add(name);
      skipWhitespace();
      offset += 1; // colon; JSON.parse already validated the syntax.
      readValue();
      skipWhitespace();
      if (source[offset] === "}") {
        offset += 1;
        return;
      }
      offset += 1; // comma; JSON.parse already validated the syntax.
    }
    throw new SyntaxError("unterminated JSON object");
  };

  const readArray = (): void => {
    offset += 1;
    skipWhitespace();
    if (source[offset] === "]") {
      offset += 1;
      return;
    }
    while (offset < source.length) {
      readValue();
      skipWhitespace();
      if (source[offset] === "]") {
        offset += 1;
        return;
      }
      offset += 1; // comma; JSON.parse already validated the syntax.
    }
    throw new SyntaxError("unterminated JSON array");
  };

  readValue();
}

async function sha256Hex(snapshot: Uint8Array): Promise<string> {
  if (!globalThis.crypto?.subtle) {
    throw new Error("Web Crypto SHA-256 is unavailable in this runtime");
  }
  const digest = await globalThis.crypto.subtle.digest("SHA-256", snapshot as BufferSource);
  return Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/** Create a manifest from exact caller-supplied snapshot bytes. */
export async function createRegistryManifest(
  registry: string,
  snapshot: Uint8Array
): Promise<RegistryManifest> {
  validateRegistry(registry);
  return {
    registry,
    schema_version: 1,
    sha256: await sha256Hex(snapshot),
    size_bytes: snapshot.byteLength
  };
}

/** Serialize a manifest using the canonical v1 field order and one trailing LF. */
export function serializeRegistryManifest(manifest: RegistryManifest): string {
  const validated = validateManifest(manifest);
  return JSON.stringify({
    registry: validated.registry,
    schema_version: validated.schema_version,
    sha256: validated.sha256,
    size_bytes: validated.size_bytes
  }) + "\n";
}

/** Parse and verify one manifest against exact caller-supplied snapshot bytes. */
export async function parseAndVerifyRegistryManifest(
  source: string,
  expectedRegistry: string,
  snapshot: Uint8Array
): Promise<RegistryManifest> {
  validateRegistry(expectedRegistry);
  const parsed: unknown = JSON.parse(source);
  rejectDuplicateObjectMembers(source);
  const manifest = validateManifest(parsed);
  if (manifest.registry !== expectedRegistry) {
    throw new TypeError(`registry family does not match ${expectedRegistry}`);
  }
  const expected = await createRegistryManifest(expectedRegistry, snapshot);
  if (manifest.sha256 !== expected.sha256 || manifest.size_bytes !== expected.size_bytes) {
    throw new TypeError("snapshot fingerprint or byte length does not match");
  }
  return manifest;
}

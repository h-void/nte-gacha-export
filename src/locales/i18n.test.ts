import { describe, expect, it } from "vitest";
import { resources, UI_LOCALES } from "./resources";

function collectKeys(obj: object, prefix = ""): string[] {
  const keys: string[] = [];
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k;
    if (v && typeof v === "object" && !Array.isArray(v)) {
      keys.push(...collectKeys(v, full));
    } else {
      keys.push(full);
    }
  }
  return keys.toSorted();
}

describe("i18n locale parity", () => {
  const baseKeys = collectKeys(resources.en.translation);

  it("has identical translation keys across all UI locales", () => {
    for (const { code } of UI_LOCALES) {
      expect(collectKeys(resources[code].translation), `locale ${code} key mismatch`).toEqual(
        baseKeys,
      );
    }
  });
});

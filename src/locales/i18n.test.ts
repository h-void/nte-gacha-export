import { describe, expect, it } from 'vitest'
import { resources, UI_LOCALES } from './resources'

function collectKeys(obj: Record<string, unknown>, prefix = ''): string[] {
  const keys: string[] = []
  for (const [k, v] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${k}` : k
    if (v && typeof v === 'object' && !Array.isArray(v)) {
      keys.push(...collectKeys(v as Record<string, unknown>, full))
    } else {
      keys.push(full)
    }
  }
  return keys.sort()
}

describe('i18n locale parity', () => {
  const baseKeys = collectKeys(resources.en.translation as unknown as Record<string, unknown>)

  it('has identical translation keys across all UI locales', () => {
    for (const { code } of UI_LOCALES) {
      const target = resources[code].translation as unknown as Record<string, unknown>
      expect(collectKeys(target), `locale ${code} key mismatch`).toEqual(baseKeys)
    }
  })
})

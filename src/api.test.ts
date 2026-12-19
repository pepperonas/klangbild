import { describe, expect, it } from 'vitest'
import { CANCELLED_MESSAGE, formatError } from './api'

describe('formatError', () => {
  it('passes the readable backend sentence through unchanged', () => {
    const msg = 'Dein Antigravity-Kontingent ist aufgebraucht. Es wird in 13 Std. 22 Min. zurückgesetzt.'
    expect(formatError(msg)).toBe(msg)
  })

  it('drops the technical "Error: " prefix of Error objects', () => {
    expect(formatError(new Error('Etwas ging schief.'))).toBe('Etwas ging schief.')
    expect(formatError('TypeError: Failed to fetch')).toBe('Failed to fetch')
  })

  it('never shows an empty banner', () => {
    expect(formatError(undefined)).toBe('Unbekannter Fehler. Bitte erneut versuchen.')
    expect(formatError('   ')).toBe('Unbekannter Fehler. Bitte erneut versuchen.')
  })

  it('keeps the cancel text identical to the backend', () => {
    expect(CANCELLED_MESSAGE).toBe('Die Erstellung wurde abgebrochen.')
  })
})

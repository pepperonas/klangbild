import { fireEvent, render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { App } from './App'

describe('klangbild Studio GUI', () => {
  it('defaults Original-Nähe to 85% Close Studio Twin and switches cleanly between Klang & Bild Studio and Bild-Atelier', async () => {
    render(<App />)

    expect(await screen.findByText('Neon 65 %')).toBeTruthy()
    expect(screen.getByText('klangbild')).toBeTruthy()
    expect(screen.getByText('85 %')).toBeTruthy()
    expect(screen.getByText('ENGER STIL- & GROOVE-ZWILLING')).toBeTruthy()

    // Switch to standalone Bild-Atelier mode
    const atelierTab = screen.getByRole('button', { name: /Bild-Atelier/i })
    fireEvent.click(atelierTab)
    expect(screen.getByText('Bild-Atelier & Stil-Parameter')).toBeTruthy()
    expect(
      screen.getByRole('button', { name: /Bildwerk mit Antigravity Neon erschaffen/i }),
    ).toBeTruthy()

    // Adjust Original-Nähe slider to 35 % -> Stil-Transfer tier
    const slider = screen.getByLabelText('Original-Nähe in Prozent')
    fireEvent.change(slider, { target: { value: '35' } })
    expect(screen.getByText('35 %')).toBeTruthy()
    expect(screen.getByText('FREIE NEUINTERPRETATION')).toBeTruthy()
  })
})

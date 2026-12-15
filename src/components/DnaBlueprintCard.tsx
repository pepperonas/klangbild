import type { ReferenceDna } from '../types'

interface Props {
  dna: ReferenceDna
  thumbnailUrl: string | null
}

const ROLE_COLORS: Record<string, string> = {
  intro: '#64748b',
  build_transition: '#f59e0b',
  verse_groove: '#38bdf8',
  drop: '#f97316',
  breakdown: '#a855f7',
  outro: '#475569',
}

const ROLE_LABELS: Record<string, string> = {
  intro: 'Intro',
  build_transition: 'Build',
  verse_groove: 'Groove',
  drop: 'Drop',
  breakdown: 'Break',
  outro: 'Outro',
}

export function DnaBlueprintCard({ dna, thumbnailUrl }: Props) {
  const stemOrder: Array<{ key: string; label: string; color: string }> = [
    { key: 'drums', label: 'Drums', color: '#f59e0b' },
    { key: 'bass', label: 'Bass', color: '#f97316' },
    { key: 'other', label: 'Harmonie', color: '#22d3ee' },
    { key: 'vocals', label: 'Vocals', color: '#c084fc' },
  ]

  const kick16 = dna.drum_grid_16.kick ?? []
  const snare16 = dna.drum_grid_16.snare ?? []
  const hat16 = dna.drum_grid_16.hat ?? []

  return (
    <div className="dna-card">
      <div className="dna-header">
        {thumbnailUrl && (
          <img src={thumbnailUrl} alt="Referenz" className="dna-thumb" />
        )}
        <div className="dna-title-wrap">
          <div className="dna-eyebrow">
            CLEAN-ROOM STEM-DNA · {dna.analysis_backend.toUpperCase()}
          </div>
          <h3 className="dna-title" title={dna.source_title}>
            {dna.source_title}
          </h3>
          <div className="dna-badges">
            <span className="pill pill-amber">{dna.bpm.toFixed(1)} BPM</span>
            <span className="pill pill-cyan">
              {dna.camelot} · {dna.key_name}
            </span>
            <span className="pill">Swing {dna.swing_percent.toFixed(1)} %</span>
            <span className="pill">{dna.lufs_integrated.toFixed(1)} LUFS</span>
          </div>
        </div>
      </div>

      {/* 4-Bar Chord Turnaround */}
      <div className="dna-block">
        <div className="dna-block-label">Harmonischer 4-Takt-Turnaround &amp; Kern-Noten</div>
        <div className="chord-strip">
          {dna.chord_loop_4bar.map((ch, idx) => (
            <div key={idx} className="chord-cell">
              <span className="chord-bar">T{idx + 1}</span>
              <strong>{ch}</strong>
            </div>
          ))}
        </div>
        <div className="note-pills">
          <span>Bass: {dna.top_bass_notes.join(' · ') || '—'}</span>
          <span>Lead: {dna.top_lead_notes.join(' · ') || '—'}</span>
        </div>
      </div>

      {/* Demucs Stem Balance */}
      <div className="dna-block">
        <div className="dna-block-label">Demucs Stem-Energieverteilung</div>
        <div className="stem-bars">
          {stemOrder.map((st) => {
            const pct = Math.round((dna.stem_shares[st.key] ?? 0) * 100)
            return (
              <div key={st.key} className="stem-row">
                <span className="stem-name">{st.label}</span>
                <div className="stem-track">
                  <div
                    className="stem-fill"
                    style={{ width: `${Math.min(100, pct * 1.9)}%`, background: st.color }}
                  />
                </div>
                <span className="stem-pct">{pct} %</span>
              </div>
            )
          })}
        </div>
      </div>

      {/* 16-Step Drum Groove Matrix */}
      <div className="dna-block">
        <div className="dna-block-label">16-Step Drum-Pocket (1 Takt Raster)</div>
        <div className="step-matrix">
          {[
            { label: 'KCK', vals: kick16, color: '#f59e0b' },
            { label: 'SNR', vals: snare16, color: '#fb7185' },
            { label: 'HAT', vals: hat16, color: '#22d3ee' },
          ].map((row) => (
            <div key={row.label} className="step-row">
              <span className="step-row-name">{row.label}</span>
              <div className="step-leds">
                {row.vals.slice(0, 16).map((v, i) => (
                  <span
                    key={i}
                    className={`step-led ${i % 4 === 0 ? 'beat-head' : ''}`}
                    style={{
                      background: v > 0.28 ? row.color : 'rgba(255,255,255,0.06)',
                      opacity: v > 0.28 ? Math.max(0.35, v) : 0.45,
                    }}
                    title={`Step ${i + 1}: ${Math.round(v * 100)}%`}
                  />
                ))}
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Structural Section Timeline */}
      <div className="dna-block">
        <div className="dna-block-label">
          Dramaturgie ({dna.total_bars} Takte · {Math.floor(dna.duration_sec / 60)}:
          {String(Math.round(dna.duration_sec % 60)).padStart(2, '0')} min)
        </div>
        <div className="section-timeline">
          {dna.sections.map((sec, idx) => (
            <div
              key={idx}
              className="section-seg"
              style={{
                background: ROLE_COLORS[sec.role] ?? '#475569',
                opacity: 0.4 + 0.6 * sec.energy,
              }}
              title={`Takte ${sec.bar_start}–${sec.bar_end} (${ROLE_LABELS[sec.role] ?? sec.role}) · Energie ${Math.round(sec.energy * 100)}%`}
            />
          ))}
        </div>
        <div className="section-legend">
          <span><i style={{ background: '#f97316' }} /> Drop</span>
          <span><i style={{ background: '#38bdf8' }} /> Groove</span>
          <span><i style={{ background: '#a855f7' }} /> Breakdown</span>
          <span><i style={{ background: '#f59e0b' }} /> Build</span>
        </div>
      </div>
    </div>
  )
}

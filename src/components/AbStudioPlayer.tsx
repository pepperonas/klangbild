import { useEffect, useRef, useState } from 'react'
import { Pause, Play, RotateCcw } from 'lucide-react'
import { loadLocalMediaUrl } from '../api'
import type { QaReport, ReferenceDna } from '../types'

interface Props {
  referenceAudioPath: string | null
  referenceDna: ReferenceDna | null
  takeAudioPath: string | null
  takeQa: QaReport | null
  takeLabel: string
}

const BAND_ORDER = [
  '25-50Hz',
  '50-100Hz',
  '100-200Hz',
  '200-400Hz',
  '400-800Hz',
  '800-1600Hz',
  '1600-3200Hz',
  '3200-6400Hz',
  '6400-12800Hz',
  '12800-20000Hz',
]

const BAND_SHORT = ['32', '63', '125', '250', '500', '1k', '2k', '4k', '8k', '16k']

export function AbStudioPlayer({
  referenceAudioPath,
  referenceDna,
  takeAudioPath,
  takeQa,
  takeLabel,
}: Props) {
  // 0 = 100% Original (A), 100 = 100% Neues Werk (B)
  const [crossfade, setCrossfade] = useState<number>(takeAudioPath ? 100 : 0)
  const [playing, setPlaying] = useState(false)
  const [currentTime, setCurrentTime] = useState(0)
  const [duration, setDuration] = useState(0)
  const [refUrl, setRefUrl] = useState<string | null>(null)
  const [takeUrl, setTakeUrl] = useState<string | null>(null)

  const refAudioEl = useRef<HTMLAudioElement | null>(null)
  const takeAudioEl = useRef<HTMLAudioElement | null>(null)

  useEffect(() => {
    let active = true
    loadLocalMediaUrl(referenceAudioPath).then((u) => {
      if (active) setRefUrl(u)
    })
    return () => {
      active = false
    }
  }, [referenceAudioPath])

  useEffect(() => {
    let active = true
    loadLocalMediaUrl(takeAudioPath).then((u) => {
      if (active) {
        setTakeUrl(u)
        if (u) setCrossfade(100)
      }
    })
    return () => {
      active = false
    }
  }, [takeAudioPath])

  // Equal-power studio A/B crossfade curve
  useEffect(() => {
    const x = crossfade / 100
    const gainA = Math.cos(x * Math.PI * 0.5)
    const gainB = Math.sin(x * Math.PI * 0.5)
    if (refAudioEl.current) refAudioEl.current.volume = refUrl && takeUrl ? gainA : 1
    if (takeAudioEl.current) takeAudioEl.current.volume = refUrl && takeUrl ? gainB : 1
  }, [crossfade, refUrl, takeUrl])

  const togglePlay = async () => {
    const primary = takeUrl ? takeAudioEl.current : refAudioEl.current
    if (!primary) return
    if (playing) {
      refAudioEl.current?.pause()
      takeAudioEl.current?.pause()
      setPlaying(false)
    } else {
      if (refAudioEl.current && takeAudioEl.current && refUrl && takeUrl) {
        refAudioEl.current.currentTime = takeAudioEl.current.currentTime
      }
      await Promise.allSettled([
        refUrl ? refAudioEl.current?.play() : Promise.resolve(),
        takeUrl ? takeAudioEl.current?.play() : Promise.resolve(),
      ])
      setPlaying(true)
    }
  }

  const seekTo = (ratio: number) => {
    const target = Math.max(0, Math.min(1, ratio)) * (duration || 1)
    if (refAudioEl.current) refAudioEl.current.currentTime = target
    if (takeAudioEl.current) takeAudioEl.current.currentTime = target
    setCurrentTime(target)
  }

  const resetStart = () => {
    seekTo(0)
  }

  const activePeaks =
    (crossfade >= 50 ? takeQa?.waveform_peaks : referenceDna?.waveform_peaks) ??
    takeQa?.waveform_peaks ??
    referenceDna?.waveform_peaks ??
    []

  const fmtTime = (s: number) =>
    `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}`

  return (
    <div className="ab-deck">
      {refUrl && (
        <audio
          ref={refAudioEl}
          src={refUrl}
          onLoadedMetadata={(e) => {
            if (!takeUrl) setDuration(e.currentTarget.duration || 0)
          }}
          onTimeUpdate={(e) => {
            if (!takeUrl) setCurrentTime(e.currentTarget.currentTime)
          }}
          onEnded={() => setPlaying(false)}
        />
      )}
      {takeUrl && (
        <audio
          ref={takeAudioEl}
          src={takeUrl}
          onLoadedMetadata={(e) => setDuration(e.currentTarget.duration || 0)}
          onTimeUpdate={(e) => setCurrentTime(e.currentTarget.currentTime)}
          onEnded={() => {
            refAudioEl.current?.pause()
            setPlaying(false)
          }}
        />
      )}

      <div className="ab-top-row">
        <div className="ab-transport">
          <button
            type="button"
            className="btn-icon-play"
            onClick={togglePlay}
            disabled={!refUrl && !takeUrl}
            aria-label={playing ? 'Pause' : 'Abspielen'}
          >
            {playing ? <Pause size={18} /> : <Play size={18} />}
          </button>
          <button
            type="button"
            className="btn-icon-subtle"
            onClick={resetStart}
            disabled={!refUrl && !takeUrl}
            title="Zum Anfang"
          >
            <RotateCcw size={15} />
          </button>
          <div className="ab-time">
            <strong>{fmtTime(currentTime)}</strong>
            <span> / {fmtTime(duration)}</span>
          </div>
          <span className="ab-active-label">{takeLabel}</span>
        </div>

        {/* Synchronized A/B Crossfader */}
        {refUrl && takeUrl && (
          <div className="ab-crossfader">
            <button
              type="button"
              className={`ab-snap ${crossfade <= 10 ? 'active-a' : ''}`}
              onClick={() => setCrossfade(0)}
            >
              A · ORIGINAL
            </button>
            <input
              type="range"
              min={0}
              max={100}
              value={crossfade}
              onChange={(e) => setCrossfade(Number(e.target.value))}
              aria-label="A/B Crossfader Original zu Neuem Werk"
            />
            <button
              type="button"
              className={`ab-snap ${crossfade >= 90 ? 'active-b' : ''}`}
              onClick={() => setCrossfade(100)}
            >
              B · NEUES WERK
            </button>
          </div>
        )}
      </div>

      {/* Interactive Waveform Scrub Bar */}
      <div
        className="waveform-strip"
        onClick={(e) => {
          const rect = e.currentTarget.getBoundingClientRect()
          seekTo((e.clientX - rect.left) / Math.max(1, rect.width))
        }}
      >
        {activePeaks.length > 0 ? (
          activePeaks.map((pk, idx) => {
            const pct = idx / activePeaks.length
            const played = duration > 0 && pct <= currentTime / duration
            return (
              <span
                key={idx}
                className={`wf-bar ${played ? 'is-played' : ''} ${crossfade < 50 ? 'wf-amber' : 'wf-cyan'}`}
                style={{ height: `${Math.max(8, Math.round(pk * 100))}%` }}
              />
            )
          })
        ) : (
          <div className="wf-empty">
            Referenz laden oder Werk generieren für synchronisierten A/B-Waveform-Vergleich
          </div>
        )}
      </div>

      {/* Zero-Noise QA Telemetry & Dual 10-Band Spectrum Comparison */}
      {(takeQa || referenceDna) && (
        <div className="qa-spectrum-row">
          {takeQa && (
            <div className="qa-metrics">
              <span className={`qa-pill ${takeQa.passed ? 'qa-ok' : 'qa-warn'}`}>
                {takeQa.passed ? '✓ ZERO-NOISE STUDIO GATE' : '⚠ QA HINWEIS'}
              </span>
              <span className="qa-stat">
                DNA-Nähe <strong>{takeQa.similarity_score.toFixed(0)} %</strong>
              </span>
              <span className="qa-stat">
                Noise p10 <strong>{takeQa.noise_floor_hf_p10_db.toFixed(1)} dB</strong>
              </span>
              <span className="qa-stat">
                Master <strong>{takeQa.lufs_integrated.toFixed(1)} LUFS</strong>
              </span>
              <span className="qa-stat">
                True Peak <strong>{takeQa.true_peak_dbfs.toFixed(1)} dBFS</strong>
              </span>
            </div>
          )}

          <div className="spectrum-10band" title="10-Band Spektrum: Amber = Original, Cyan = Neues Werk">
            {BAND_ORDER.map((band, idx) => {
              const refDb = referenceDna?.octave_spectrum_db[band]
              const newDb = takeQa?.octave_spectrum_db[band]
              const toPct = (db: number | undefined) =>
                db === undefined ? 0 : Math.max(6, Math.min(100, ((db + 58) / 46) * 100))
              return (
                <div key={band} className="spec-col">
                  <div className="spec-bars">
                    {refDb !== undefined && (
                      <span className="spec-bar-ref" style={{ height: `${toPct(refDb)}%` }} />
                    )}
                    {newDb !== undefined && (
                      <span className="spec-bar-new" style={{ height: `${toPct(newDb)}%` }} />
                    )}
                  </div>
                  <span className="spec-hz">{BAND_SHORT[idx]}</span>
                </div>
              )
            })}
          </div>
        </div>
      )}
    </div>
  )
}

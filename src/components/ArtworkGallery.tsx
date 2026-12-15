import { useEffect, useState } from 'react'
import { ExternalLink, Eye } from 'lucide-react'
import { loadLocalMediaUrl, revealInFinder } from '../api'
import type { ArtworkAsset } from '../types'

interface Props {
  artworks: ArtworkAsset[]
  referenceImageUrl: string | null
}

export function ArtworkGallery({ artworks, referenceImageUrl }: Props) {
  const [urls, setUrls] = useState<Record<string, string>>({})
  const [selectedIdx, setSelectedIdx] = useState(0)
  const [showRefCompare, setShowRefCompare] = useState(false)

  useEffect(() => {
    let active = true
    Promise.all(
      artworks.map(async (a) => {
        const u = await loadLocalMediaUrl(a.file_path)
        return [a.file_path, u] as const
      }),
    ).then((entries) => {
      if (!active) return
      const next: Record<string, string> = {}
      for (const [p, u] of entries) {
        if (u) next[p] = u
      }
      setUrls(next)
    })
    setSelectedIdx(0)
    return () => {
      active = false
    }
  }, [artworks])

  if (artworks.length === 0) {
    return (
      <div className="artwork-empty">
        {referenceImageUrl ? (
          <div className="artwork-ref-preview">
            <img src={referenceImageUrl} alt="Referenz-Vorlage" />
            <span>Referenz-Bildvorlage geladen · bereit für Nano Banana Artwork</span>
          </div>
        ) : (
          <span>Noch kein Artwork generiert — erscheint hier automatisch nach dem Lauf.</span>
        )}
      </div>
    )
  }

  const current = artworks[Math.min(selectedIdx, artworks.length - 1)]
  const currentUrl = current ? urls[current.file_path] : null

  return (
    <div className="artwork-gallery">
      <div className="artwork-toolbar">
        <div className="artwork-tabs">
          {artworks.map((art, i) => (
            <button
              key={art.file_path}
              type="button"
              className={`art-tab ${i === selectedIdx ? 'is-active' : ''}`}
              onClick={() => setSelectedIdx(i)}
            >
              {art.aspect_ratio}
            </button>
          ))}
        </div>

        <div className="artwork-actions">
          {referenceImageUrl && (
            <button
              type="button"
              className={`btn-mini ${showRefCompare ? 'is-active' : ''}`}
              onClick={() => setShowRefCompare((v) => !v)}
            >
              <Eye size={13} /> Original ↔ Neu
            </button>
          )}
          {current && (
            <button
              type="button"
              className="btn-mini"
              onClick={() => revealInFinder(current.file_path)}
              title="Im Finder zeigen"
            >
              <ExternalLink size={13} /> Finder
            </button>
          )}
        </div>
      </div>

      <div className={`artwork-stage ${showRefCompare && referenceImageUrl ? 'is-split' : ''}`}>
        {showRefCompare && referenceImageUrl && (
          <figure className="artwork-pane">
            <img src={referenceImageUrl} alt="Original-Vorlage" />
            <figcaption>A · Original-Vorlage</figcaption>
          </figure>
        )}
        <figure className="artwork-pane">
          {currentUrl ? (
            <img src={currentUrl} alt={`Generated ${current.aspect_ratio}`} />
          ) : (
            <div className="art-loading">Lade Artwork…</div>
          )}
          {showRefCompare && <figcaption>B · Neues Werk ({current?.aspect_ratio})</figcaption>}
        </figure>
      </div>
    </div>
  )
}

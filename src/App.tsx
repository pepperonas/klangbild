import { useEffect, useMemo, useState } from 'react'
import {
  Disc3,
  Download,
  FolderArchive,
  Image as ImageIcon,
  Link2,
  Loader2,
  Sparkles,
  Square,
  Trash2,
  Upload,
  Wand2,
} from 'lucide-react'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import {
  cancelGeneration,
  CANCELLED_MESSAGE,
  formatError,
  createWork,
  deleteProject,
  exportTakeBundle,
  fetchStudioStatus,
  ingestLocalReference,
  ingestUrlReference,
  isTauriRuntime,
  listProjects,
  loadLocalMediaUrl,
  pickAudioOrImageFile,
  pickExportDirectory,
  refineTake,
  subscribeAgyProgress,
} from './api'
import { AbStudioPlayer } from './components/AbStudioPlayer'
import { ArtworkGallery } from './components/ArtworkGallery'
import { DnaBlueprintCard } from './components/DnaBlueprintCard'
import type {
  AspectRatio,
  DurationPreset,
  IngestedReference,
  MasteringPreset,
  NeonModel,
  ProjectRecord,
  StudioStatus,
  TakeRecord,
  VocalMode,
} from './types'

type WorkspaceTab = 'studio' | 'atelier' | 'archive'

const ERA_PALETTES = [
  { value: 'auto_reference', label: 'Automatisch aus Original-DNA' },
  { value: '90s_euro_disco_house', label: '90s Euro-House & Symphonic Disco' },
  { value: '80s_italo_analog', label: '80s Italo & Analog Synthwave' },
  { value: 'lofi_rhodes_breakbeat', label: 'Lo-Fi Rhodes & Crisp Breakbeat' },
  { value: 'french_filter_funk', label: 'French Filter-Funk & Clavinet' },
  { value: 'stadium_electro_rock', label: 'Stadium Electro-Rock & Big Riff' },
  { value: 'speed_power_metal', label: 'High-Speed Power-Metal (96 kHz Amp)' },
  { value: 'newwave_jangle_pop', label: 'New-Wave 12-String Jangle Pop' },
  { value: 'modern_neosoul_rnb', label: 'Warm Neo-Soul & Modern R&B' },
]

const VISUAL_STYLES = [
  { value: 'reference_inspired_vinyl', label: 'Eng am Referenzbild & Klangbild' },
  { value: 'swiss_vinyl_sleeve', label: 'Vinyl-Atelier · Zeitloses Editorial' },
  { value: '80s_chrome_airbrush', label: '80s Chrome & Retro Airbrush' },
  { value: 'dark_carbon_gold', label: 'Obsidian Carbon & Warmes Gold' },
  { value: 'analog_35mm_cinema', label: '35mm Analog-Fotografie & Korn' },
  { value: 'arcade_neon_night', label: 'Nacht-Neon & Lichtspuren' },
]

const PROMPT_CHIPS_STUDIO = [
  'Im Zweifel sehr nah an Groove, Bass-Pocket und Harmonie des Originals bleiben',
  'Im Breakdown warme Rhodes-Akkorde für einen Gänsehaut-Moment, danach voller Drop',
  'Sub-Bass trocken und druckvoll, eigene einprägsame Lead-Hook im selben Tonart-Gefühl',
  'Artwork farblich und atmosphärisch ans Referenz-Cover anlehnen, ohne Text/Logos',
]

const PROMPT_CHIPS_ATELIER = [
  'Komposition, Lichtstimmung und Farbwelt stark an der Bildvorlage orientieren, neues Motiv mit eigenem Charme',
  'Ikonisches Album-Cover mit filmischer Tiefe, fühlbaren Materialien und ruhigem Fokus',
  'Keine Schriftzüge, keine Wasserzeichen, keine fremden Markenlogos',
]

function describeTwinTier(pct: number, isAtelier: boolean): { badge: string; hint: string } {
  if (pct >= 75) {
    return {
      badge: isAtelier ? 'ENGE VISUELLE STIL- & LICHT-TREUE' : 'ENGER STIL- & GROOVE-ZWILLING',
      hint: isAtelier
        ? 'Hält Komposition, Lichtstimmung, Farbwelt und Atmosphäre eng an der Bildvorlage — erschafft daraus ein eigenständiges Originalmotiv mit eigenem Charme.'
        : 'Hält BPM, Tonart/Camelot, Swing-Pocket, 4-Takt-Dramaturgie und 10-Band-Klangfarbe eng am Original — komponiert darüber eine eigenständige Geschwister-Melodie mit eigenem Charme.',
    }
  }
  if (pct >= 45) {
    return {
      badge: 'CHARAKTER-HOMMAGE',
      hint: isAtelier
        ? 'Übernimmt Farbklang und Epochen-Ästhetik der Vorlage mit freier Motiv- und Perspektivwahl.'
        : 'Übernimmt Tempo-Zone, Energie-Sog und harmonische Wendungen des Originals mit freier Instrumentierung und neuen Arrangement-Akzenten.',
    }
  }
  return {
    badge: 'FREIE NEUINTERPRETATION',
    hint: isAtelier
      ? 'Übersetzt das Thema der Vorlage in eine bewusst neue visuelle Stil- und Lichtwelt.'
      : 'Übersetzt die harmonische Seele der Vorlage in eine bewusst neue Stil- und Klangwelt.',
  }
}

const DEFAULT_ARTIST = 'klangbild Studio'
const ARTIST_STORAGE_KEY = 'klangbild.artist'
/** Placeholder title the backend stores until Antigravity has named the work. */
const UNTITLED = 'Unbenanntes Werk'

function loadSavedArtist(): string {
  try {
    return localStorage.getItem(ARTIST_STORAGE_KEY) ?? DEFAULT_ARTIST
  } catch {
    return DEFAULT_ARTIST
  }
}

function saveArtist(value: string) {
  try {
    localStorage.setItem(ARTIST_STORAGE_KEY, value)
  } catch {
    // storage unavailable: the field still works for this session
  }
}

/** Keeps the title field empty for still-unnamed works so Antigravity names them. */
function editableTitle(projectTitle: string): string {
  return projectTitle === UNTITLED ? '' : projectTitle
}

export function App() {
  const [tab, setTab] = useState<WorkspaceTab>('studio')
  const [status, setStatus] = useState<StudioStatus | null>(null)
  const [projects, setProjects] = useState<ProjectRecord[]>([])
  const [activeProject, setActiveProject] = useState<ProjectRecord | null>(null)
  const [selectedTakeId, setSelectedTakeId] = useState<string | null>(null)

  // Ingest state
  const [urlInput, setUrlInput] = useState('')
  const [useDemucs, setUseDemucs] = useState(true)
  const [ingesting, setIngesting] = useState(false)
  const [ingested, setIngested] = useState<IngestedReference | null>(null)
  const [refImageUrl, setRefImageUrl] = useState<string | null>(null)

  // Creative parameters ("im Zweifel stark am Original orientieren" -> default 85 %)
  // Empty title -> Antigravity names the work. Artist is remembered across sessions.
  const [title, setTitle] = useState('')
  const [artist, setArtist] = useState(loadSavedArtist)
  const [model, setModel] = useState<NeonModel>('gemini-4-neon-high')
  const [twinFidelity, setTwinFidelity] = useState(85)
  const [bpmOverride, setBpmOverride] = useState<string>('')
  const [keyOverride, setKeyOverride] = useState<string>('')
  const [eraPalette, setEraPalette] = useState('auto_reference')
  const [vocalMode, setVocalMode] = useState<VocalMode>('auto_from_reference')
  const [durationPreset, setDurationPreset] = useState<DurationPreset>('match_reference')
  const [masteringPreset, setMasteringPreset] = useState<MasteringPreset>('club_studio')
  const [punchAmount, setPunchAmount] = useState(74)
  const [warmthAmount, setWarmthAmount] = useState(66)

  // Artwork parameters
  const [artworkEnabled, setArtworkEnabled] = useState(true)
  const [artTwinFidelity, setArtTwinFidelity] = useState(84)
  const [aspectRatios, setAspectRatios] = useState<AspectRatio[]>(['1:1', '16:9'])
  const [visualStyle, setVisualStyle] = useState('reference_inspired_vinyl')
  const [colorMood, setColorMood] = useState('auto_from_sound_and_ref')
  const [includeTypography, setIncludeTypography] = useState(false)
  const [freeTextPrompt, setFreeTextPrompt] = useState('')

  // Live agy run & refinement state
  const [running, setRunning] = useState(false)
  const [liveLog, setLiveLog] = useState<string[]>([])
  const [errorBanner, setErrorBanner] = useState<string | null>(null)
  const [exportNotice, setExportNotice] = useState<string | null>(null)

  /** Shows a failure in the banner; a deliberate stop is only noted in the live log. */
  const reportError = (err: unknown) => {
    const message = formatError(err)
    if (message === CANCELLED_MESSAGE) {
      setLiveLog((prev) => [...prev, '■ Abgebrochen.'])
    } else {
      setErrorBanner(message)
    }
  }
  const [refineText, setRefineText] = useState('')
  const [refineAudio, setRefineAudio] = useState(true)
  const [refineArt, setRefineArt] = useState(false)

  useEffect(() => {
    fetchStudioStatus().then(setStatus).catch(() => {})
    listProjects().then((list) => {
      setProjects(list)
      if (list.length > 0) {
        setActiveProject(list[0])
        const lastTake = list[0].takes[list[0].takes.length - 1]
        if (lastTake) setSelectedTakeId(lastTake.id)
      }
    })
  }, [])

  useEffect(() => {
    let unlisten: (() => void) | null = null
    subscribeAgyProgress((ev) => {
      if (ev.kind === 'started') {
        setLiveLog([`▶ Antigravity Neon (${ev.model}) gestartet…`])
      } else if (ev.kind === 'conversation_initialized') {
        setLiveLog((prev) => [...prev, `✦ Session ${ev.conversation_id.slice(0, 8)} verbunden`])
      } else if (ev.kind === 'agent_delta') {
        setLiveLog((prev) => {
          const line = ev.text.trim()
          if (!line) return prev
          return [...prev.slice(-28), line]
        })
      } else if (ev.kind === 'completed') {
        setLiveLog((prev) => [
          ...prev,
          `✓ Abgeschlossen in ${ev.duration_seconds.toFixed(1)} s`,
        ])
      } else if (ev.kind === 'failed') {
        setLiveLog((prev) => [...prev, `✕ Fehler: ${ev.error}`])
      }
    }).then((fn) => {
      unlisten = fn
    })
    return () => {
      if (unlisten) unlisten()
    }
  }, [])

  // Native macOS Finder drag-and-drop into Tauri window
  useEffect(() => {
    if (!isTauriRuntime()) return
    let unlistenDrop: (() => void) | null = null
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === 'drop' && event.payload.paths.length > 0) {
          void handleLocalPathIngest(event.payload.paths[0])
        }
      })
      .then((fn) => {
        unlistenDrop = fn
      })
      .catch(() => {})
    return () => {
      if (unlistenDrop) unlistenDrop()
    }
  })

  const currentDna = ingested?.dna ?? activeProject?.reference_dna ?? null
  const currentRefAudio = ingested?.audio_path ?? activeProject?.reference_audio_path ?? null
  const currentRefImage = ingested?.image_path ?? activeProject?.reference_image_path ?? null

  useEffect(() => {
    let active = true
    loadLocalMediaUrl(currentRefImage).then((u) => {
      if (active) setRefImageUrl(u)
    })
    return () => {
      active = false
    }
  }, [currentRefImage])

  const selectedTake: TakeRecord | null = useMemo(() => {
    if (!activeProject || activeProject.takes.length === 0) return null
    return (
      activeProject.takes.find((t) => t.id === selectedTakeId) ??
      activeProject.takes[activeProject.takes.length - 1]
    )
  }, [activeProject, selectedTakeId])

  const applyIngestedReference = (res: IngestedReference) => {
    setIngested(res)
    setActiveProject(null)
    setSelectedTakeId(null)
    setTitle('')
    if (res.audio_path === null && res.image_path !== null) {
      setTab('atelier')
    }
  }

  const handleLocalPathIngest = async (path: string) => {
    setErrorBanner(null)
    setIngesting(true)
    try {
      const res = await ingestLocalReference(path, useDemucs)
      applyIngestedReference(res)
    } catch (err) {
      reportError(err)
    } finally {
      setIngesting(false)
    }
  }

  const handlePickFile = async (kind: 'audio' | 'image' | 'any') => {
    const picked = await pickAudioOrImageFile(kind)
    if (picked) {
      await handleLocalPathIngest(picked)
    }
  }

  const handleUrlIngest = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!urlInput.trim()) return
    setErrorBanner(null)
    setIngesting(true)
    try {
      const res = await ingestUrlReference(urlInput.trim(), useDemucs)
      applyIngestedReference(res)
      setUrlInput('')
    } catch (err) {
      reportError(err)
    } finally {
      setIngesting(false)
    }
  }

  const toggleRatio = (r: AspectRatio) => {
    setAspectRatios((prev) =>
      prev.includes(r) ? (prev.length > 1 ? prev.filter((x) => x !== r) : prev) : [...prev, r],
    )
  }

  const handleCreateWork = async () => {
    setErrorBanner(null)
    setExportNotice(null)
    setRunning(true)
    setLiveLog(['▶ Bereite Clean-Room Studio-Workspace vor…'])
    try {
      const isImageOnly = tab === 'atelier'
      const mode = isImageOnly
        ? 'image_only'
        : artworkEnabled
          ? 'song_and_artwork'
          : 'song_only'

      const parsedBpm = bpmOverride.trim() ? Number(bpmOverride) : null
      const proj = await createWork({
        project_id: activeProject?.id ?? null,
        title: title.trim(),
        artist: artist.trim() || DEFAULT_ARTIST,
        mode,
        model,
        reference_audio_path: currentRefAudio,
        reference_image_path: currentRefImage,
        reference_dna_path: ingested?.dna_json_path ?? null,
        song: {
          twin_fidelity: twinFidelity,
          bpm_override: parsedBpm && Number.isFinite(parsedBpm) ? parsedBpm : null,
          key_override: keyOverride.trim() || null,
          era_palette: eraPalette,
          vocal_mode: vocalMode,
          duration_preset: durationPreset,
          mastering_preset: masteringPreset,
          punch_amount: punchAmount,
          warmth_amount: warmthAmount,
        },
        artwork: {
          enabled: isImageOnly ? true : artworkEnabled,
          twin_fidelity: artTwinFidelity,
          aspect_ratios: aspectRatios,
          visual_style: visualStyle,
          color_mood: colorMood,
          include_typography: includeTypography,
          title_overlay: includeTypography && title.trim() ? title.trim() : null,
        },
        free_text_prompt: freeTextPrompt,
      })

      setActiveProject(proj)
      setTitle(editableTitle(proj.title))
      const newest = proj.takes[proj.takes.length - 1]
      if (newest) setSelectedTakeId(newest.id)
      const updatedList = await listProjects()
      setProjects(updatedList)
      fetchStudioStatus().then(setStatus).catch(() => {})
    } catch (err) {
      reportError(err)
    } finally {
      setRunning(false)
    }
  }

  const handleRefine = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!activeProject || !selectedTake || !refineText.trim()) return
    setErrorBanner(null)
    setRunning(true)
    setLiveLog([`▶ Nachschärfen auf Basis von ${selectedTake.label} (agy --resume)…`])
    try {
      const proj = await refineTake({
        projectId: activeProject.id,
        takeId: selectedTake.id,
        instruction: refineText.trim(),
        model,
        regenerateAudio: tab === 'atelier' ? false : refineAudio,
        regenerateArtwork: tab === 'atelier' ? true : refineArt,
      })
      setActiveProject(proj)
      const newest = proj.takes[proj.takes.length - 1]
      if (newest) setSelectedTakeId(newest.id)
      setRefineText('')
      setProjects(await listProjects())
    } catch (err) {
      reportError(err)
    } finally {
      setRunning(false)
    }
  }

  const handleExport = async () => {
    if (!activeProject || !selectedTake) return
    const dir = await pickExportDirectory()
    if (!dir) return
    try {
      const out = await exportTakeBundle(activeProject.id, selectedTake.id, dir)
      setExportNotice(`Exportiert (${out.exported_files.length} Dateien): ${out.export_dir}`)
    } catch (err) {
      reportError(err)
    }
  }

  const twinInfo = describeTwinTier(
    tab === 'atelier' ? artTwinFidelity : twinFidelity,
    tab === 'atelier',
  )
  const geminiFiveHour = status?.quota.find(
    (q) => q.family.includes('Gemini') && q.window.includes('Five'),
  )
  const geminiWeekly = status?.quota.find(
    (q) => q.family.includes('Gemini') && q.window.includes('Weekly'),
  )

  return (
    <div className="studio-shell">
      {/* Native macOS Overlay Titlebar */}
      <header className="titlebar" data-tauri-drag-region>
        <div className="brand-lockup" data-tauri-drag-region>
          <span className="brand-dot" />
          <span className="brand-word">klangbild</span>
          <span className="brand-sub">NEON STUDIO</span>
        </div>

        <nav className="workspace-tabs" aria-label="Studio-Modus">
          <button
            type="button"
            className={`ws-tab ${tab === 'studio' ? 'is-active' : ''}`}
            onClick={() => setTab('studio')}
          >
            <Disc3 size={15} /> Klang &amp; Bild Studio
          </button>
          <button
            type="button"
            className={`ws-tab ${tab === 'atelier' ? 'is-active' : ''}`}
            onClick={() => setTab('atelier')}
          >
            <ImageIcon size={15} /> Bild-Atelier
          </button>
          <button
            type="button"
            className={`ws-tab ${tab === 'archive' ? 'is-active' : ''}`}
            onClick={() => setTab('archive')}
          >
            <FolderArchive size={15} /> Archiv ({projects.length})
          </button>
        </nav>

        <div className="neon-status-cluster">
          <select
            value={model}
            onChange={(e) => setModel(e.target.value as NeonModel)}
            className="model-select"
            aria-label="Antigravity Neon Modell"
          >
            <option value="gemini-4-neon-high">Gemini 4 Neon · High</option>
            <option value="gemini-4-neon-xhigh">Gemini 4 Neon · XHigh</option>
            <option value="gemini-4-neon-medium">Gemini 4 Neon · Medium</option>
            <option value="gemini-4-neon-low">Gemini 4 Neon · Fast</option>
          </select>
          {geminiFiveHour && (
            <span
              className="quota-badge"
              title={`Antigravity CLI Subscription · 5h: ${geminiFiveHour.remaining_percent}% · Woche: ${geminiWeekly?.remaining_percent ?? '—'}%`}
            >
              Neon {geminiFiveHour.remaining_percent} %
            </span>
          )}
        </div>
      </header>

      {errorBanner && (
        <div className="banner banner-error" role="alert">
          <span>{errorBanner}</span>
          <button type="button" onClick={() => setErrorBanner(null)}>
            ✕
          </button>
        </div>
      )}
      {exportNotice && (
        <div className="banner banner-ok">
          <span>{exportNotice}</span>
          <button type="button" onClick={() => setExportNotice(null)}>
            ✕
          </button>
        </div>
      )}

      {tab === 'archive' ? (
        <main className="archive-grid">
          {projects.length === 0 ? (
            <div className="archive-empty">
              Noch keine gespeicherten Projekte — starte im <strong>Klang &amp; Bild Studio</strong>{' '}
              oder <strong>Bild-Atelier</strong>.
            </div>
          ) : (
            projects.map((proj) => (
              <article key={proj.id} className="archive-card">
                <div className="archive-card-head">
                  <div>
                    <span className="archive-kicker">
                      {proj.source_kind.toUpperCase()} · {proj.takes.length} TAKE(S)
                    </span>
                    <h3>{proj.title}</h3>
                    <p>{proj.artist}</p>
                  </div>
                  {proj.reference_dna && (
                    <span className="pill pill-amber">
                      {proj.reference_dna.bpm.toFixed(0)} BPM · {proj.reference_dna.camelot}
                    </span>
                  )}
                </div>
                <div className="archive-meta">{proj.source_origin}</div>
                <div className="archive-actions">
                  <button
                    type="button"
                    className="btn-primary-sm"
                    onClick={() => {
                      setIngested(null)
                      setActiveProject(proj)
                      setTitle(editableTitle(proj.title))
                      setArtist(proj.artist)
                      const last = proj.takes[proj.takes.length - 1]
                      setSelectedTakeId(last?.id ?? null)
                      setTab(last?.mode === 'image_only' ? 'atelier' : 'studio')
                    }}
                  >
                    Im Studio öffnen
                  </button>
                  <button
                    type="button"
                    className="btn-danger-sm"
                    onClick={async () => {
                      await deleteProject(proj.id)
                      const next = await listProjects()
                      setProjects(next)
                      if (activeProject?.id === proj.id) {
                        setActiveProject(next[0] ?? null)
                      }
                    }}
                    title="Projekt löschen"
                  >
                    <Trash2 size={14} />
                  </button>
                </div>
              </article>
            ))
          )}
        </main>
      ) : (
        <main className="studio-columns">
          {/* LEFT COLUMN: REFERENCE INGEST & DNA X-RAY */}
          <section className="col-panel col-left">
            <div className="panel-head">
              <span className="step-num">01</span>
              <div>
                <h2>Vorlage &amp; DNA-Analyse</h2>
                <p>
                  {tab === 'atelier'
                    ? 'Referenzbild oder YouTube-Link für Thumbnail & Stimmung'
                    : 'Song-Datei, Bild oder YouTube-Link per Drag & Drop'}
                </p>
              </div>
            </div>

            <div className="ingest-box">
              <div className="ingest-buttons">
                <button
                  type="button"
                  className="btn-upload"
                  onClick={() => handlePickFile(tab === 'atelier' ? 'image' : 'any')}
                  disabled={ingesting || running}
                >
                  {ingesting ? <Loader2 size={16} className="spin" /> : <Upload size={16} />}
                  <span>
                    {tab === 'atelier'
                      ? 'Referenzbild wählen…'
                      : 'Audio- oder Bilddatei wählen…'}
                  </span>
                </button>
              </div>

              <form className="url-form" onSubmit={handleUrlIngest}>
                <Link2 size={15} className="url-icon" />
                <input
                  type="url"
                  value={urlInput}
                  onChange={(e) => setUrlInput(e.target.value)}
                  placeholder="YouTube / SoundCloud / Bandcamp Link…"
                  disabled={ingesting || running}
                />
                <button type="submit" disabled={!urlInput.trim() || ingesting || running}>
                  Laden
                </button>
              </form>

              {tab === 'studio' && (
                <label className="demucs-toggle">
                  <input
                    type="checkbox"
                    checked={useDemucs}
                    onChange={(e) => setUseDemucs(e.target.checked)}
                  />
                  <span>
                    Demucs 4-Stem Tiefen-Analyse (Drums / Bass / Harmonie / Vocals sauber trennen)
                  </span>
                </label>
              )}
            </div>

            {ingesting && (
              <div className="ingest-progress">
                <Loader2 size={18} className="spin" />
                <span>
                  Extrahiere Clean-Room-DNA {useDemucs ? '(Demucs htdemucs + 48 kHz Grid)' : ''}…
                </span>
              </div>
            )}

            {currentDna ? (
              <DnaBlueprintCard dna={currentDna} thumbnailUrl={refImageUrl} />
            ) : refImageUrl ? (
              <div className="image-ref-card">
                <div className="dna-eyebrow">VISUELLE REFERENZVORLAGE AKTIV</div>
                <img src={refImageUrl} alt="Referenzbild" />
              </div>
            ) : (
              <div className="dna-placeholder">
                <Disc3 size={28} />
                <p>
                  Ziehe eine Audiodatei, ein Cover-Bild oder einen YouTube-Link hierher — oder
                  starte direkt aus deinen Parametern &amp; deinem Freitext.
                </p>
              </div>
            )}
          </section>

          {/* CENTER COLUMN: TACTILE PARAMETERS & FREE-TEXT DIRECTION */}
          <section className="col-panel col-center">
            <div className="panel-head">
              <span className="step-num">02</span>
              <div>
                <h2>
                  {tab === 'atelier'
                    ? 'Bild-Atelier & Stil-Parameter'
                    : 'Klang-, Charme- & Bild-Regie'}
                </h2>
                <p>Im Zweifel nah an der Seele des Originals — mit eigener Handschrift</p>
              </div>
            </div>

            <div className="meta-inputs">
              <label>
                <span>Werktitel (optional)</span>
                <input
                  type="text"
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder="Leer lassen – Antigravity benennt das Werk"
                />
              </label>
              <label>
                <span>Artist / Signatur</span>
                <input
                  type="text"
                  value={artist}
                  onChange={(e) => {
                    setArtist(e.target.value)
                    saveArtist(e.target.value)
                  }}
                  placeholder={DEFAULT_ARTIST}
                />
              </label>
            </div>

            {/* PROMINENT ORIGINAL-NÄHE (TWIN-FIDELITY) DIAL */}
            <div className="twin-card">
              <div className="twin-head">
                <div>
                  <span className="twin-kicker">ORIGINAL-NÄHE (TWIN-FIDELITY)</span>
                  <strong>{twinInfo.badge}</strong>
                </div>
                <span className="twin-value">
                  {tab === 'atelier' ? artTwinFidelity : twinFidelity} %
                </span>
              </div>
              <input
                type="range"
                min={10}
                max={96}
                value={tab === 'atelier' ? artTwinFidelity : twinFidelity}
                onChange={(e) => {
                  const v = Number(e.target.value)
                  if (tab === 'atelier') setArtTwinFidelity(v)
                  else setTwinFidelity(v)
                }}
                aria-label="Original-Nähe in Prozent"
              />
              <div className="twin-presets">
                {[
                  { pct: 92, label: '92 % · Maximal nah' },
                  { pct: 85, label: '85 % · Studio-Zwilling ★' },
                  { pct: 65, label: '65 % · Hommage' },
                  { pct: 35, label: '35 % · Stil-Transfer' },
                ].map((p) => {
                  const cur = tab === 'atelier' ? artTwinFidelity : twinFidelity
                  return (
                    <button
                      key={p.pct}
                      type="button"
                      className={`chip-btn ${Math.abs(cur - p.pct) <= 3 ? 'is-active' : ''}`}
                      onClick={() => {
                        if (tab === 'atelier') setArtTwinFidelity(p.pct)
                        else setTwinFidelity(p.pct)
                      }}
                    >
                      {p.label}
                    </button>
                  )
                })}
              </div>
              <p className="twin-hint">{twinInfo.hint}</p>
            </div>

            {tab === 'studio' && (
              <div className="param-grid">
                <label>
                  <span>Klangwelt / Ära</span>
                  <select value={eraPalette} onChange={(e) => setEraPalette(e.target.value)}>
                    {ERA_PALETTES.map((p) => (
                      <option key={p.value} value={p.value}>
                        {p.label}
                      </option>
                    ))}
                  </select>
                </label>

                <label>
                  <span>Stimme &amp; Chöre (Zero-Noise)</span>
                  <select
                    value={vocalMode}
                    onChange={(e) => setVocalMode(e.target.value as VocalMode)}
                  >
                    <option value="auto_from_reference">Automatisch wie Vorlage</option>
                    <option value="instrumental">Rein Instrumental / Lead-Hook</option>
                    <option value="formant_choir">Mehrstimmiger Vokal-Formant-Chor</option>
                    <option value="vocoder_hook">Synthetischer Vocoder-Akzent</option>
                  </select>
                </label>

                <label>
                  <span>Arrangement-Länge</span>
                  <select
                    value={durationPreset}
                    onChange={(e) => setDurationPreset(e.target.value as DurationPreset)}
                  >
                    <option value="match_reference">Original-Länge übernehmen</option>
                    <option value="loop30s">0:30 · Kompakter Loop / Teaser</option>
                    <option value="compact120s">2:00 · Kurz-Arrangement</option>
                    <option value="radio165s">2:45 · Radio Single</option>
                    <option value="full_anthem240s">4:00 · Volle 9-Akt-Dramaturgie</option>
                  </select>
                </label>

                <label>
                  <span>Mastering &amp; Zielmedium</span>
                  <select
                    value={masteringPreset}
                    onChange={(e) => setMasteringPreset(e.target.value as MasteringPreset)}
                  >
                    <option value="club_studio">Club &amp; Studio (-10.8 LUFS)</option>
                    <option value="streaming">Streaming Master (-14.0 LUFS)</option>
                    <option value="game_soundtrack">Game Pack (-16 LUFS + 18s Drop)</option>
                  </select>
                </label>

                <label>
                  <span>
                    Tempo ({currentDna ? `Ref ${currentDna.bpm.toFixed(1)} BPM` : 'Optional'})
                  </span>
                  <input
                    type="number"
                    step="0.5"
                    min="60"
                    max="220"
                    value={bpmOverride}
                    onChange={(e) => setBpmOverride(e.target.value)}
                    placeholder={currentDna ? `${currentDna.bpm.toFixed(1)} (Locked)` : 'z. B. 125'}
                  />
                </label>

                <label>
                  <span>Tonart ({currentDna ? `Ref ${currentDna.key_name}` : 'Optional'})</span>
                  <input
                    type="text"
                    value={keyOverride}
                    onChange={(e) => setKeyOverride(e.target.value)}
                    placeholder={currentDna ? `${currentDna.key_name} (Locked)` : 'z. B. D Minor'}
                  />
                </label>

                <label className="slider-field">
                  <span>Drum- &amp; Bass-Punch ({punchAmount} %)</span>
                  <input
                    type="range"
                    min={20}
                    max={100}
                    value={punchAmount}
                    onChange={(e) => setPunchAmount(Number(e.target.value))}
                  />
                </label>

                <label className="slider-field">
                  <span>Analoge Wärme ({warmthAmount} %)</span>
                  <input
                    type="range"
                    min={20}
                    max={100}
                    value={warmthAmount}
                    onChange={(e) => setWarmthAmount(Number(e.target.value))}
                  />
                </label>
              </div>
            )}

            {/* ARTWORK CONTROLS (Always shown in Atelier, toggleable in Studio) */}
            <div className="artwork-config-card">
              <div className="art-cfg-head">
                <label className="art-switch">
                  {tab === 'studio' && (
                    <input
                      type="checkbox"
                      checked={artworkEnabled}
                      onChange={(e) => setArtworkEnabled(e.target.checked)}
                    />
                  )}
                  <span>
                    {tab === 'atelier'
                      ? 'Nano Banana Bild-Formate & Ästhetik'
                      : 'Passende Bild- & Cover-Suite mitgenerieren (Nano Banana)'}
                  </span>
                </label>
              </div>

              {(tab === 'atelier' || artworkEnabled) && (
                <div className="art-cfg-body">
                  <div className="ratio-chips">
                    {(
                      [
                        { id: '1:1', label: '1:1 Cover' },
                        { id: '16:9', label: '16:9 Stage / YouTube' },
                        { id: '9:16', label: '9:16 Story' },
                      ] as const
                    ).map((r) => (
                      <button
                        key={r.id}
                        type="button"
                        className={`chip-btn ${aspectRatios.includes(r.id) ? 'is-active-cyan' : ''}`}
                        onClick={() => toggleRatio(r.id)}
                      >
                        {r.label}
                      </button>
                    ))}
                  </div>

                  <div className="param-grid-2">
                    <label>
                      <span>Visueller Stil</span>
                      <select
                        value={visualStyle}
                        onChange={(e) => setVisualStyle(e.target.value)}
                      >
                        {VISUAL_STYLES.map((s) => (
                          <option key={s.value} value={s.value}>
                            {s.label}
                          </option>
                        ))}
                      </select>
                    </label>
                    <label>
                      <span>Farblicht / Mood</span>
                      <select value={colorMood} onChange={(e) => setColorMood(e.target.value)}>
                        <option value="auto_from_sound_and_ref">Aus Klang &amp; Vorlage</option>
                        <option value="warm_sunset_amber">Warmes Gold &amp; Abendrot</option>
                        <option value="midnight_cyan_chrome">Mitternachtsblau &amp; Chrom</option>
                        <option value="monochrome_editorial">Monochrom &amp; Kontrast</option>
                      </select>
                    </label>
                  </div>

                  <label className="demucs-toggle">
                    <input
                      type="checkbox"
                      checked={includeTypography}
                      onChange={(e) => setIncludeTypography(e.target.checked)}
                    />
                    <span>Werktitel dezent als Cover-Typografie einarbeiten</span>
                  </label>
                </div>
              )}
            </div>

            {/* FREE-TEXT BRIEF */}
            <div className="freetext-box">
              <div className="freetext-head">
                <span>Freitext-Regie &amp; persönliche Nuancen</span>
              </div>
              <textarea
                rows={3}
                value={freeTextPrompt}
                onChange={(e) => setFreeTextPrompt(e.target.value)}
                placeholder={
                  tab === 'atelier'
                    ? 'Beschreibe Motiv, Licht, Perspektive oder was vom Referenzbild übernommen bzw. neu interpretiert werden soll…'
                    : 'Beschreibe besondere Wünsche für Groove, Instrumente, Breakdown, Emotion oder Cover-Motiv…'
                }
              />
              <div className="prompt-chips">
                {(tab === 'atelier' ? PROMPT_CHIPS_ATELIER : PROMPT_CHIPS_STUDIO).map((chip) => (
                  <button
                    key={chip}
                    type="button"
                    className="prompt-chip"
                    onClick={() =>
                      setFreeTextPrompt((prev) => (prev ? `${prev}\n${chip}` : chip))
                    }
                  >
                    + {chip}
                  </button>
                ))}
              </div>
            </div>

            <div className="launch-bar">
              {running ? (
                <button
                  type="button"
                  className="btn-cancel"
                  onClick={() => cancelGeneration()}
                >
                  <Square size={15} /> Lauf abbrechen
                </button>
              ) : (
                <button
                  type="button"
                  className="btn-launch"
                  onClick={handleCreateWork}
                  disabled={ingesting}
                >
                  <Sparkles size={17} />
                  <span>
                    {tab === 'atelier'
                      ? 'Bildwerk mit Antigravity Neon erschaffen'
                      : artworkEnabled
                        ? 'Song + Artwork mit Antigravity Neon erschaffen'
                        : 'Zero-Noise Song mit Antigravity Neon erschaffen'}
                  </span>
                </button>
              )}
            </div>
          </section>

          {/* RIGHT COLUMN: ARTWORK STAGE, A/B CROSSFADER, LIVE AGY CONSOLE & REFINEMENT */}
          <section className="col-panel col-right">
            <div className="panel-head">
              <span className="step-num">03</span>
              <div>
                <h2>Ergebnis, A/B-Deck &amp; Nachschärfen</h2>
                <p>Synchronisierter Original-Vergleich &amp; verlustfreie Take-Historie</p>
              </div>
              {activeProject && selectedTake && (
                <button
                  type="button"
                  className="btn-export"
                  onClick={handleExport}
                  title="WAV + M4A (mit eingebettetem Cover) + PNGs exportieren"
                >
                  <Download size={14} /> Export
                </button>
              )}
            </div>

            {/* Take Version Switcher */}
            {activeProject && activeProject.takes.length > 0 && (
              <div className="take-strip">
                {activeProject.takes.map((t) => (
                  <button
                    key={t.id}
                    type="button"
                    className={`take-pill ${selectedTake?.id === t.id ? 'is-active' : ''}`}
                    onClick={() => setSelectedTakeId(t.id)}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
            )}

            {/* Artwork Showcase */}
            <ArtworkGallery
              artworks={selectedTake?.artworks ?? []}
              referenceImageUrl={refImageUrl}
            />

            {/* Synchronized A/B Audio Player */}
            {tab === 'studio' && (
              <AbStudioPlayer
                referenceAudioPath={currentRefAudio}
                referenceDna={currentDna}
                takeAudioPath={selectedTake?.m4a_path ?? selectedTake?.wav_path ?? null}
                takeQa={selectedTake?.qa_report ?? null}
                takeLabel={
                  selectedTake
                    ? `${activeProject?.title ?? title} · ${selectedTake.label}`
                    : currentDna
                      ? `Referenz bereit: ${currentDna.source_title}`
                      : 'Bereit'
                }
              />
            )}

            {/* Iterative Refinement via agy --resume */}
            {activeProject && selectedTake && !running && (
              <form className="refine-box" onSubmit={handleRefine}>
                <div className="refine-head">
                  <span>
                    <Wand2 size={13} /> Nachschärfen in derselben Neon-Session (neuer Take)
                  </span>
                  {tab === 'studio' && (
                    <div className="refine-targets">
                      <label>
                        <input
                          type="checkbox"
                          checked={refineAudio}
                          onChange={(e) => setRefineAudio(e.target.checked)}
                        />
                        Musik
                      </label>
                      <label>
                        <input
                          type="checkbox"
                          checked={refineArt}
                          onChange={(e) => setRefineArt(e.target.checked)}
                        />
                        Artwork
                      </label>
                    </div>
                  )}
                </div>
                <div className="refine-row">
                  <input
                    type="text"
                    value={refineText}
                    onChange={(e) => setRefineText(e.target.value)}
                    placeholder={
                      tab === 'atelier'
                        ? 'z. B. Mehr warmer Kontrast, Perspektive tiefer…'
                        : 'z. B. Bass im Drop 2 dB druckvoller, Hi-Hats sanfter…'
                    }
                  />
                  <button type="submit" disabled={!refineText.trim()}>
                    Verfeinern
                  </button>
                </div>
              </form>
            )}

            {/* Live Antigravity Neon Console / Summary */}
            <div className="console-card">
              <div className="console-head">
                <span>ANTIGRAVITY NEON LIVE-PROTOKOLL</span>
                {running && <Loader2 size={13} className="spin" />}
              </div>
              <div className="console-body">
                {liveLog.length > 0 ? (
                  liveLog.map((line, idx) => (
                    <div key={idx} className="console-line">
                      {line}
                    </div>
                  ))
                ) : selectedTake ? (
                  <div className="console-summary">{selectedTake.prompt_summary}</div>
                ) : (
                  <div className="console-idle">
                    agy CLI bereit ({status?.agy_bin ?? '~/.local/bin/agy'}) · Zero-Noise 48/96 kHz
                    DSP &amp; Nano Banana aktiv.
                  </div>
                )}
              </div>
            </div>
          </section>
        </main>
      )}
    </div>
  )
}

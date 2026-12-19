import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import type {
  AgyProgressEvent,
  CreateWorkRequest,
  ExportOutcome,
  IngestedReference,
  NeonModel,
  ProjectRecord,
  StudioStatus,
} from './types'

/** Exact text the backend sends when the user stops a running generation. */
export const CANCELLED_MESSAGE = 'Die Erstellung wurde abgebrochen.'

/**
 * Turns whatever a failed call rejected with into the text for the banner.
 * The backend already sends readable German sentences; this only unwraps
 * `Error` objects and drops the technical "Error: " prefix.
 */
export function formatError(err: unknown): string {
  const raw =
    err instanceof Error ? err.message : typeof err === 'string' ? err : String(err ?? '')
  const text = raw.replace(/^(Error|TypeError):\s*/, '').trim()
  return text || 'Unbekannter Fehler. Bitte erneut versuchen.'
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export async function fetchStudioStatus(): Promise<StudioStatus> {
  if (!isTauriRuntime()) {
    return {
      agy_bin: '~/.local/bin/agy (Preview Mode)',
      agy_available: true,
      yt_dlp_available: true,
      ffmpeg_available: true,
      dsp_ready: true,
      data_dir: '~/Library/Application Support/io.celox.klangbild',
      quota: [
        { family: 'Gemini Models', window: 'Five Hour', remaining_percent: 65, resets_at: null },
        { family: 'Gemini Models', window: 'Weekly', remaining_percent: 36, resets_at: null },
      ],
    }
  }
  return invoke<StudioStatus>('get_studio_status')
}

export async function pickAudioOrImageFile(kind: 'audio' | 'image' | 'any'): Promise<string | null> {
  if (!isTauriRuntime()) return null
  const filters =
    kind === 'audio'
      ? [{ name: 'Audio', extensions: ['mp3', 'm4a', 'wav', 'flac', 'ogg', 'aac', 'aiff'] }]
      : kind === 'image'
        ? [{ name: 'Bilder', extensions: ['png', 'jpg', 'jpeg', 'webp'] }]
        : [
            {
              name: 'Audio & Bilder',
              extensions: ['mp3', 'm4a', 'wav', 'flac', 'ogg', 'aac', 'png', 'jpg', 'jpeg', 'webp'],
            },
          ]
  const res = await open({ multiple: false, directory: false, filters })
  return typeof res === 'string' ? res : null
}

export async function pickExportDirectory(): Promise<string | null> {
  if (!isTauriRuntime()) return null
  const res = await open({ multiple: false, directory: true })
  return typeof res === 'string' ? res : null
}

export async function ingestLocalReference(
  path: string,
  useDemucs: boolean,
): Promise<IngestedReference> {
  return invoke<IngestedReference>('ingest_local_reference', { path, useDemucs })
}

export async function ingestUrlReference(
  url: string,
  useDemucs: boolean,
): Promise<IngestedReference> {
  return invoke<IngestedReference>('ingest_url_reference', { url, useDemucs })
}

export async function listProjects(): Promise<ProjectRecord[]> {
  if (!isTauriRuntime()) return []
  return invoke<ProjectRecord[]>('list_projects')
}

export async function deleteProject(projectId: string): Promise<void> {
  if (!isTauriRuntime()) return
  await invoke('delete_project', { projectId })
}

export async function createWork(req: CreateWorkRequest): Promise<ProjectRecord> {
  return invoke<ProjectRecord>('create_work', { req })
}

export async function refineTake(params: {
  projectId: string
  takeId: string
  instruction: string
  model: NeonModel
  regenerateAudio: boolean
  regenerateArtwork: boolean
}): Promise<ProjectRecord> {
  return invoke<ProjectRecord>('refine_take', params)
}

export async function cancelGeneration(): Promise<boolean> {
  if (!isTauriRuntime()) return false
  return invoke<boolean>('cancel_generation')
}

export async function exportTakeBundle(
  projectId: string,
  takeId: string,
  destinationDir: string,
): Promise<ExportOutcome> {
  const out = await invoke<ExportOutcome>('export_take_bundle', {
    projectId,
    takeId,
    destinationDir,
  })
  try {
    await revealItemInDir(out.export_dir)
  } catch {
    // non-fatal if Finder reveal is unavailable
  }
  return out
}

export async function revealInFinder(path: string): Promise<void> {
  if (!isTauriRuntime()) return
  await revealItemInDir(path)
}

const blobUrlCache = new Map<string, string>()

export async function loadLocalMediaUrl(path: string | null | undefined): Promise<string | null> {
  if (!path) return null
  const cached = blobUrlCache.get(path)
  if (cached) return cached
  if (!isTauriRuntime()) return null

  const payload = await invoke<{ mime: string; base64: string }>('read_media_base64', { path })
  const binStr = atob(payload.base64)
  const bytes = new Uint8Array(binStr.length)
  for (let i = 0; i < binStr.length; i++) {
    bytes[i] = binStr.charCodeAt(i)
  }
  const url = URL.createObjectURL(new Blob([bytes], { type: payload.mime }))
  blobUrlCache.set(path, url)
  return url
}

export async function subscribeAgyProgress(
  handler: (ev: AgyProgressEvent) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {}
  return listen<AgyProgressEvent>('klangbild://agy-progress', (event) => {
    handler(event.payload)
  })
}

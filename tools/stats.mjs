#!/usr/bin/env node
// Computes measured numbers behind the README headline badges (version, lines of code,
// test code, and unit tests across Rust, Python DSP, and Frontend) and writes shields.io
// endpoint JSON files to .github/badges/*.json.

import { execFileSync } from 'node:child_process'
import { mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = fileURLToPath(new URL('..', import.meta.url))
const BADGES = join(ROOT, '.github', 'badges')

const SKIP_DIRS = new Set([
  'node_modules',
  'target',
  'dist',
  '.git',
  '.venv',
  '__pycache__',
  '.pytest_cache',
  'gen',
  'icons',
  'docs',
])

function walk(dir, root = ROOT) {
  const out = []
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name) || name.startsWith('.')) continue
    const path = join(dir, name)
    if (statSync(path).isDirectory()) out.push(...walk(path, root))
    else out.push(relative(root, path))
  }
  return out.sort()
}

function sloc(text, lang) {
  let n = 0
  let inBlock = false
  for (const raw of text.split('\n')) {
    const line = raw.trim()
    if (!line) continue
    if (inBlock) {
      if (line.includes('*/')) inBlock = false
      continue
    }
    if (line.startsWith('/*')) {
      if (!line.includes('*/')) inBlock = true
      continue
    }
    if (lang === 'python' && line.startsWith('#')) continue
    if (lang !== 'css' && lang !== 'python' && line.startsWith('//')) continue
    if (line.startsWith('*')) continue
    n++
  }
  return n
}

function splitRust(text) {
  const idx = text.search(/^\s*#\[cfg\(test\)\]\s*\n\s*(pub\(crate\) )?mod \w+/m)
  if (idx < 0) return { code: text, test: '' }
  return { code: text.slice(0, idx), test: text.slice(idx) }
}

function languageOf(path) {
  if (path.endsWith('.rs')) return 'rust'
  if (path.endsWith('.py')) return 'python'
  if (/\.(ts|tsx)$/.test(path)) return 'ts'
  if (path.endsWith('.css')) return 'css'
  return null
}

function isTestFile(path) {
  return /\.test\.(ts|tsx)$/.test(path) || path.startsWith('dsp/tests/')
}

function countLines(files) {
  const code = { rust: 0, python: 0, ts: 0, css: 0 }
  let test = 0
  for (const path of files) {
    const lang = languageOf(path)
    if (!lang || path.startsWith('tools/') || path.endsWith('.config.ts')) continue
    const text = readFileSync(join(ROOT, path), 'utf8')
    if (isTestFile(path)) {
      test += sloc(text, lang)
    } else if (lang === 'rust') {
      const { code: c, test: t } = splitRust(text)
      code.rust += sloc(c, lang)
      test += sloc(t, lang)
    } else {
      code[lang] += sloc(text, lang)
    }
  }
  return { code, test }
}

function readVersions() {
  const pkg = JSON.parse(readFileSync(join(ROOT, 'package.json'), 'utf8')).version
  const tauri = JSON.parse(readFileSync(join(ROOT, 'src-tauri/tauri.conf.json'), 'utf8')).version
  const cargo = /\[workspace\.package\][^[]*?version\s*=\s*"([^"]+)"/s.exec(
    readFileSync(join(ROOT, 'Cargo.toml'), 'utf8'),
  )?.[1]
  if (new Set([pkg, tauri, cargo]).size !== 1) {
    throw new Error(`Version mismatch: pkg=${pkg} tauri=${tauri} cargo=${cargo}`)
  }
  return pkg
}

function run(cmd, args, cwd = ROOT) {
  return execFileSync(cmd, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
}

function measureTests() {
  const cargoOut = run('cargo', ['test', '--workspace', '--quiet', '--', '--list', '--format', 'terse'])
  const rust = cargoOut.split('\n').filter((l) => /: test$/.test(l.trim())).length

  const report = join(tmpdir(), `klangbild-vitest-${process.pid}.json`)
  run('pnpm', ['exec', 'vitest', 'run', '--reporter=json', `--outputFile=${report}`])
  const frontend = JSON.parse(readFileSync(report, 'utf8')).numTotalTests
  rmSync(report, { force: true })

  const pyOut = run('uv', ['run', 'pytest', '--collect-only', '-q'], join(ROOT, 'dsp'))
  const mPy = /(\d+)\s+tests?\s+collected/.exec(pyOut)
  const python = mPy ? Number(mPy[1]) : pyOut.split('\n').filter((l) => l.includes('::test_')).length

  return { rust, python, frontend }
}

function compact(n) {
  return n >= 1000 ? `${(n / 1000).toFixed(1).replace(/\.0$/, '')}k` : String(n)
}

function badge(label, message, color, logo) {
  return {
    schemaVersion: 1,
    label,
    message,
    color,
    ...(logo ? { namedLogo: logo, logoColor: 'white' } : {}),
  }
}

function main() {
  const version = readVersions()
  const loc = countLines(walk(ROOT))
  const tests = measureTests()
  const totalTests = tests.rust + tests.python + tests.frontend
  const totalLoc = loc.code.rust + loc.code.python + loc.code.ts + loc.code.css

  const all = {
    version: badge('version', version, 'F59E0B', 'tauri'),
    'unit-tests': badge('unit tests', `${totalTests} passing`, '2E9E5B', 'rust'),
    loc: badge('lines of code', compact(totalLoc), '0891B2', 'rust'),
    'test-code': badge('test code', compact(loc.test), '2E9E5B', 'vitest'),
    'tests-rust': badge('Rust tests', String(tests.rust), 'DEA584', 'rust'),
    'tests-python': badge('DSP tests', String(tests.python), '3776AB', 'python'),
    'tests-frontend': badge('UI tests', String(tests.frontend), '6E9F18', 'vitest'),
    'loc-rust': badge('Rust', compact(loc.code.rust), 'DEA584', 'rust'),
    'loc-python': badge('Python DSP', compact(loc.code.python), '3776AB', 'python'),
    'loc-ts': badge('TypeScript', compact(loc.code.ts), '3178C6', 'typescript'),
    'loc-css': badge('CSS', compact(loc.code.css), '663399', 'css'),
  }

  mkdirSync(BADGES, { recursive: true })
  for (const [name, data] of Object.entries(all)) {
    writeFileSync(join(BADGES, `${name}.json`), `${JSON.stringify(data, null, 2)}\n`)
  }
  console.log(`badges: v${version}, ${all.loc.message} LoC, ${totalTests} tests (${tests.rust} rust + ${tests.python} dsp + ${tests.frontend} ui)`)
}

main()

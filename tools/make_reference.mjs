// Reference output from the npm package @audio/filter-oberheim, for the test that compares the
// Rust port with it sample by sample (src/filter/tests.rs, `the_port_matches_the_package`).
//
//   mkdir /tmp/oberheim && cd /tmp/oberheim && npm pack @audio/filter-oberheim@1.3.0
//   tar -xzf audio-filter-oberheim-1.3.0.tgz
//   node tools/make_reference.mjs /tmp/oberheim/package
//
// Writes tests/reference/: the input signals (impulse, saw, noise) and each case's output as raw
// little-endian 32-bit floats (.f32), and cases.json with each case's settings. The inputs are
// 32-bit floats, so the Rust test reads exactly the same samples; the filter runs in 64 bits in
// both, as the package keeps its states in a Float64Array.
import { writeFileSync, mkdirSync } from 'node:fs'
import { join, resolve, dirname } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const packageDir = process.argv[2]
if (!packageDir) {
	console.error('usage: node tools/make_reference.mjs <folder of the unpacked package>')
	process.exit(1)
}
const pkg = await import(pathToFileURL(join(resolve(packageDir), 'oberheim.js')))
const { oberheimBlock, oberheimFade } = pkg
const version = JSON.parse((await import('node:fs')).readFileSync(join(packageDir, 'package.json'))).version

const FS = 48000
const N = 12000
const BLOCK = 128
const FADE = 0.02   // as the package's audio.js
const out = join(dirname(fileURLToPath(import.meta.url)), '..', 'tests', 'reference')
mkdirSync(out, { recursive: true })

// mulberry32: a small seeded generator, so the noise is the same every time.
function mulberry32 (seed) {
	return () => {
		seed |= 0; seed = seed + 0x6D2B79F5 | 0
		let t = Math.imul(seed ^ seed >>> 15, 1 | seed)
		t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t
		return ((t ^ t >>> 14) >>> 0) / 4294967296
	}
}

const inputs = {
	impulse: Float32Array.from({ length: N }, (_, i) => i === 0 ? 1 : 0),
	// A naive saw at 110 Hz, ±0.5.
	saw110: Float32Array.from({ length: N }, (_, i) => ((i * 110 / FS) % 1) - 0.5),
	// White noise, ±0.5, seed 1.
	noise: (() => { let r = mulberry32(1); return Float32Array.from({ length: N }, () => r() - 0.5) })(),
}
for (const [name, data] of Object.entries(inputs)) writeFileSync(join(out, `${name}.f32`), Buffer.from(data.buffer))

// Each case: an input, fc, resonance and type; `switches`, [sample, type] pairs, change the type
// on a block boundary as the package's audio.js does (a 20 ms fade).
const cases = [
	{ name: 'impulse-lp-1000-r0', input: 'impulse', fc: 1000, resonance: 0, type: 'lowpass' },
	{ name: 'impulse-hp-1000-r05', input: 'impulse', fc: 1000, resonance: 0.5, type: 'highpass' },
	{ name: 'impulse-bp-500-r09', input: 'impulse', fc: 500, resonance: 0.9, type: 'bandpass' },
	{ name: 'impulse-notch-2000-r03', input: 'impulse', fc: 2000, resonance: 0.3, type: 'notch' },
	{ name: 'saw-lp-800-r08', input: 'saw110', fc: 800, resonance: 0.8, type: 'lowpass' },
	{ name: 'saw-bp-3000-r05', input: 'saw110', fc: 3000, resonance: 0.5, type: 'bandpass' },
	{ name: 'saw-hp-20000-r06', input: 'saw110', fc: 20000, resonance: 0.6, type: 'highpass' },
	{ name: 'saw-lp-1000-r1', input: 'saw110', fc: 1000, resonance: 1, type: 'lowpass' },
	{ name: 'noise-lp-5000-r095', input: 'noise', fc: 5000, resonance: 0.95, type: 'lowpass' },
	{ name: 'noise-notch-300-r02', input: 'noise', fc: 300, resonance: 0.2, type: 'notch' },
	{ name: 'saw-fade-lp-hp', input: 'saw110', fc: 1200, resonance: 0.7, type: 'lowpass', switches: [[4096, 'highpass']] },
	{ name: 'noise-fade-restart', input: 'noise', fc: 2500, resonance: 0.5, type: 'lowpass', switches: [[4096, 'highpass'], [4096 + 384, 'notch']] },
]

for (const c of cases) {
	const data = Float64Array.from(inputs[c.input])
	const s = new Float64Array(2)
	const set = Float64Array.of(c.fc, c.resonance, FS)
	const fade = Float64Array.of(1, 1 / (FADE * FS), 0, 0, 0)
	const switches = new Map(c.switches || [])
	let type = c.type
	for (let at = 0; at < N; at += BLOCK) {
		if (switches.has(at)) {
			// audio.js: a fade from the type in force, then the block with the new one.
			oberheimFade(fade, type)
			type = switches.get(at)
		}
		oberheimBlock(data.subarray(at, Math.min(at + BLOCK, N)), s, set, type, fade)
	}
	writeFileSync(join(out, `${c.name}.f32`), Buffer.from(Float32Array.from(data).buffer))
}
writeFileSync(join(out, 'cases.json'), JSON.stringify({ package: '@audio/filter-oberheim', version, sampleRate: FS, samples: N, cases }, null, 1) + '\n')
console.log(`${cases.length} cases from @audio/filter-oberheim ${version} in ${out}`)

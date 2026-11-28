import { copyFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { fileURLToPath, URL } from 'node:url';
import mdx from '@astrojs/mdx';
import svelte from '@astrojs/svelte';
import tailwindcss from '@tailwindcss/vite';
import type { AstroIntegration } from 'astro';
import { defineConfig } from 'astro/config';
import type { Plugin } from 'vite';

function takumiPrerenderWasm(): Plugin {
	const virtualId = '\0takumi-prerender-wasm';
	const require = createRequire(import.meta.url);
	const imageResponseEntry = require.resolve('@takumi-rs/image-response');
	const takumiJsEntry = createRequire(imageResponseEntry).resolve('takumi-js');
	const wasmPath = createRequire(takumiJsEntry).resolve('@takumi-rs/wasm/takumi_wasm_bg.wasm');

	return {
		name: 'takumi-prerender-wasm',
		enforce: 'pre',
		resolveId(id) {
			if (id === '@takumi-rs/wasm/auto' || id === wasmPath) {
				return virtualId;
			}
			return null;
		},
		load(id) {
			if (id === virtualId) {
				return `import { readFile } from 'node:fs/promises';\nexport default () => readFile(${JSON.stringify(wasmPath)});\n`;
			}
			return null;
		}
	};
}

function copyCloudflareHeaders(): AstroIntegration {
	return {
		name: 'copy-cloudflare-headers',
		hooks: {
			'astro:build:done': async ({ dir }) => {
				await copyFile(new URL('./_headers', import.meta.url), new URL('_headers', dir));
			}
		}
	};
}

export default defineConfig({
	site: 'https://framegui.app',
	output: 'static',
	publicDir: './static',
	trailingSlash: 'never',
	build: {
		format: 'file'
	},
	integrations: [mdx(), svelte(), copyCloudflareHeaders()],
	markdown: {
		shikiConfig: {
			themes: {
				light: 'github-light',
				dark: 'github-dark'
			},
			defaultColor: 'light',
			wrap: null,
			transformers: [
				{
					name: 'frame-raw-code',
					pre(node) {
						node.properties['data-raw-code'] = this.source;
					},
					code(node) {
						node.properties['data-code-block'] = '';
					}
				}
			]
		}
	},
	vite: {
		plugins: [tailwindcss(), takumiPrerenderWasm()],
		resolve: {
			alias: {
				$lib: fileURLToPath(new URL('./src/lib', import.meta.url))
			}
		},
		server: {
			host: '127.0.0.1'
		}
	}
});

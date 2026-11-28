// Start the website dev server, then run node scripts/render-og-artwork.mjs [origin].
import { writeFile } from 'node:fs/promises';
import { chromium } from 'playwright-core';

const browser = await chromium.launch({
	channel: 'chrome',
	args: ['--enable-unsafe-swiftshader']
});

try {
	const page = await browser.newPage({
		viewport: { width: 1200, height: 630 },
		deviceScaleFactor: 1,
		reducedMotion: 'reduce',
		colorScheme: 'dark'
	});
	await page.goto(process.argv[2] ?? 'http://127.0.0.1:5173');
	const hero = page.locator('section:has(> [data-hero-shader])');
	await page.addStyleTag({ content: `
		section:has(> [data-hero-shader]) {
			position: fixed; inset: 0; z-index: 9999; margin: 0; padding: 0;
			border-radius: 0; background: var(--background);
		}
		section:has(> [data-hero-shader]) > :not([data-hero-shader]) { visibility: hidden; }
	` });
	await page.waitForFunction(() => document.documentElement.classList.contains('dark') &&
		document.querySelector('[data-hero-shader][data-ready="true"] canvas')?.width === 1200);
	// Only the capture and its shader canvas should contribute pixels, even with dev tooling open.
	const shader = await hero.screenshot({ style: `
		* { visibility: hidden !important; }
		section:has(> [data-hero-shader]), [data-hero-shader], [data-hero-shader] canvas { visibility: visible !important; }
	` });
	const png = await page.evaluate(async (shaderUrl) => {
		const width = 1200, height = 630;
		const canvas = document.createElement('canvas');
		canvas.width = width;
		canvas.height = height;
		const ctx = canvas.getContext('2d', { willReadFrequently: true });
		const load = async (src) => {
			const img = new Image();
			img.src = src;
			await img.decode();
			return img;
		};
		ctx.fillStyle = getComputedStyle(document.documentElement).getPropertyValue('--background').trim();
		ctx.fillRect(0, 0, width, height);
		const background = ctx.getImageData(0, 0, 1, 1).data;
		ctx.drawImage(await load(shaderUrl), 0, 0);
		const field = ctx.getImageData(0, 0, width, height);
		ctx.clearRect(0, 0, width, height);

		// At 32% of the native capture, the card's right edge cuts through the preview pane.
		const workspace = await load('/media/landing/hero-dark.webp');
		const chrome = await load('/media/macos-traffic-lights.svg');
		const left = 800, top = 106, scale = 0.32;
		const windowWidth = workspace.width * scale;
		const windowHeight = workspace.height * scale;
		ctx.save();
		ctx.beginPath();
		ctx.roundRect(left, top, windowWidth, windowHeight, 24 * scale);
		ctx.clip();
		ctx.drawImage(workspace, left, top, windowWidth, windowHeight);
		ctx.drawImage(chrome, left, top, windowWidth, windowHeight);
		ctx.restore();
		const image = ctx.getImageData(0, 0, width, height);
		const smooth = (start, end, value) => {
			const t = Math.max(0, Math.min(1, (value - start) / (end - start)));
			return t ** 3 * (t * (t * 6 - 15) + 10);
		};
		let seed = 0x6a09e667;
		for (let y = 0; y < height; y++) {
			for (let x = 0; x < width; x++) {
				// Keep the hero pattern across the canvas, with soft clearance behind the lower-left type.
				const title = Math.hypot((x - 300) / 520, (y - 510) / 190);
				const fieldOpacity = 0.12 + 0.88 * smooth(0, 1.25, title);
				const windowOpacity = 1 - smooth(290, 505, y);
				// Stochastic rounding prevents bands in the long, dark fade.
				seed ^= seed << 13;
				seed ^= seed >>> 17;
				seed ^= seed << 5;
				const threshold = (seed >>> 0) / 4294967296;
				const index = (y * width + x) * 4;
				const alpha = windowOpacity * image.data[index + 3] / 255;
				image.data[index + 3] = 255;
				for (let c = 0; c < 3; c++) {
					const shader = field.data[index + c];
					const fieldColor = background[c] + fieldOpacity * (shader - background[c]);
					image.data[index + c] = Math.floor(fieldColor + alpha * (image.data[index + c] - fieldColor) + threshold);
				}
			}
		}
		ctx.putImageData(image, 0, 0);
		return canvas.toDataURL('image/png').split(',')[1];
	}, 'data:image/png;base64,' + shader.toString('base64'));
	await writeFile(new URL('../src/lib/seo/assets/frame-studio.png', import.meta.url), Buffer.from(png, 'base64'));
} finally {
	await browser.close();
}

import { ImageResponse } from '@takumi-rs/image-response';
import interRegularDataUri from '$lib/assets/fonts/inter/Inter-Regular.woff2?inline';
import artwork from './assets/frame-studio.png?inline';
import brandMark from '$lib/site/assets/logo.svg?raw';
import { siteConfig } from '$lib/site/site';
import { ogThemeColors, toSvgColor } from '$lib/seo/og-theme';

const OG_WIDTH = 1200;
const OG_HEIGHT = 630;
type TakumiElement = {
	type: string;
	props: Record<string, unknown>;
	key: string | null;
};

type TakumiChild = TakumiElement | string;

type OgImageOptions =
	| { kind: 'home'; title: string; description: string }
	| { kind: 'document'; title: string; category: string };

const el = (
	type: string,
	props: Record<string, unknown> = {},
	...children: TakumiChild[]
): TakumiElement => ({
	type,
	key: null,
	props:
		children.length === 0
			? props
			: {
					...props,
					children: children.length === 1 ? children[0] : children
				}
});

const dataUriToArrayBuffer = (dataUri: string) => {
	const base64 = dataUri.slice(dataUri.indexOf(',') + 1);

	if (typeof Buffer !== 'undefined') {
		const bytes = Buffer.from(base64, 'base64');
		return bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
	}

	const binary = atob(base64);
	const bytes = new Uint8Array(binary.length);
	for (let index = 0; index < binary.length; index += 1) {
		bytes[index] = binary.charCodeAt(index);
	}
	return bytes.buffer;
};

const takumiFontLoaders = [
	{
		key: 'inter-regular',
		name: 'Inter',
		weight: 400,
		style: 'normal' as const,
		data: () => dataUriToArrayBuffer(interRegularDataUri)
	}
];

const colors = ogThemeColors.dark;
const logo = `data:image/svg+xml,${encodeURIComponent(
	brandMark.replaceAll('currentColor', toSvgColor(colors.foreground))
)}`;

function createComponent(options: OgImageOptions) {
	const { title } = options;
	const isHome = options.kind === 'home';
	const titleSize = isHome ? 88 : title.length > 70 ? 60 : title.length > 44 ? 68 : 76;

	return el(
		'div',
		{
			style: {
				position: 'relative',
				display: 'flex',
				width: '100%',
				height: '100%',
				overflow: 'hidden',
				backgroundColor: colors.background,
				color: colors.foreground,
				fontFamily: 'Inter, sans-serif',
				fontWeight: 400
			}
		},
		el('img', {
			src: artwork,
			alt: '',
			width: OG_WIDTH,
			height: OG_HEIGHT,
			style: { position: 'absolute', inset: 0 }
		}),
		el(
			'div',
			{
				style: {
					position: 'absolute',
					left: 76,
					top: 64,
					display: 'flex',
					alignItems: 'center',
					gap: 12
				}
			},
			el('img', { src: logo, alt: '', width: 28, height: 28 }),
			el(
				'div',
				{
					style: {
						fontSize: 28,
						lineHeight: 1,
						letterSpacing: '-0.035em',
						transform: 'translateY(-2px)'
					}
				},
				siteConfig.name
			)
		),
		el(
			'div',
			{
				style: {
					position: 'absolute',
					left: 76,
					bottom: 76,
					width: 1048,
					display: 'flex',
					flexDirection: 'column',
					alignItems: 'flex-start',
					gap: 24
				}
			},
			...(options.kind === 'document'
				? [
						el(
							'div',
							{
								style: {
									display: 'flex',
									alignItems: 'center',
									gap: 12,
									fontSize: 20,
									letterSpacing: '0.12em',
									color: colors.accent,
									textTransform: 'uppercase'
								}
							},
							el('div', {
								style: { width: 7, height: 7, borderRadius: 2, backgroundColor: colors.accent }
							}),
							options.category
						)
					]
				: []),
			el(
				'div',
				{
					style: {
						width: isHome ? 1048 : 1000,
						fontSize: titleSize,
						lineHeight: 1.08,
						textWrap: 'balance',
						overflowWrap: 'anywhere',
						lineClamp: 3
					}
				},
				title
			),
			...(options.kind === 'home'
				? [
						el(
							'div',
							{ style: { color: colors.foregroundMuted, fontSize: 30, lineHeight: 1.3 } },
							options.description
						)
					]
				: [])
		)
	);
}

export async function createOgImage(options: OgImageOptions) {
	const response = new ImageResponse(createComponent(options), {
		width: OG_WIDTH,
		height: OG_HEIGHT,
		format: 'png',
		fonts: takumiFontLoaders,
		headers: {
			'content-type': 'image/png',
			'cache-control': 'public, max-age=3600'
		}
	});

	await response.ready;
	return response;
}

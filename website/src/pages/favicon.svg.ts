import type { APIRoute } from 'astro';
import { siteConfig } from '$lib/site/site';

export const GET: APIRoute = () => {
	const svg = siteConfig.logoRaw
		.replace('<svg ', '<svg style="color: #18181b" ')
		.replace(
			'</svg>',
			'<style>@media(prefers-color-scheme:dark){svg{color:#fafafa!important}}</style></svg>'
		);
	return new Response(svg, {
		headers: {
			'content-type': 'image/svg+xml; charset=utf-8',
			'cache-control': 'public, max-age=3600'
		}
	});
};

import type { APIRoute } from 'astro';
import { createOgImage } from '$lib/seo/og-image';

export const GET: APIRoute = () =>
	createOgImage({
		kind: 'home',
		title: 'Every format. One workspace.',
		description: 'Convert video, audio, and images in one native workspace.'
	});

import type { RequestHandler } from './$types';
import { createOgImage } from '$lib/seo/og-image';

export const prerender = true;

export const GET: RequestHandler = () =>
	createOgImage({
		kind: 'home',
		title: 'Every format.',
		description: 'One workspace for video, audio, and images.'
	});

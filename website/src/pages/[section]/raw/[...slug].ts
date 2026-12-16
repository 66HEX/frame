import type { APIRoute, GetStaticPaths } from 'astro';
import {
	getContentSectionByPathname,
	getContentSectionRawSource,
	getPublishedRawParams
} from '$lib/content/sections';

const normalize = (value: string) => value.replace(/^\/+|\/+$/g, '');

export const getStaticPaths: GetStaticPaths = () =>
	getPublishedRawParams().map((params) => ({ params }));

export const GET: APIRoute = ({ params }) => {
	const sectionParam = normalize(params.section ?? '');
	const sectionPath = sectionParam ? `/${sectionParam}` : '/';
	const section = getContentSectionByPathname(sectionPath);
	if (!section) {
		return new Response('Section not found', { status: 404 });
	}

	const slugParam = normalize(params.slug ?? '');
	const targetSlug = slugParam === '' || slugParam === 'index' ? '' : slugParam;
	const content = getContentSectionRawSource(section.id, targetSlug);

	if (!content) {
		return new Response('Document not found', { status: 404 });
	}

	return new Response(content, {
		headers: {
			'Content-Type': 'text/markdown; charset=utf-8',
			'Cache-Control': 'public, max-age=60',
			'X-Robots-Tag': 'noindex'
		}
	});
};

import type { APIRoute, GetStaticPaths } from 'astro';
import { contentSections } from '$lib/content/sections';
import { getSearchIndex } from '$lib/features/docs/docs-search-index';

export const getStaticPaths: GetStaticPaths = () =>
	contentSections.map((section) => ({
		params: { section: section.id }
	}));

export const GET: APIRoute = ({ params }) => {
	const sectionId = params.section ?? '';
	const index = getSearchIndex(sectionId);

	return new Response(JSON.stringify(index), {
		headers: {
			'content-type': 'application/json; charset=utf-8',
			'cache-control': 'public, max-age=3600'
		}
	});
};

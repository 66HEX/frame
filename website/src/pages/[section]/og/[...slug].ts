import type { APIRoute, GetStaticPaths } from 'astro';
import { createOgImage } from '$lib/seo/og-image';
import {
	contentSections,
	getContentSectionByPathname,
	getContentSectionManifest,
	getContentSectionMetadata
} from '$lib/content/sections';

export const getStaticPaths: GetStaticPaths = () =>
	contentSections.flatMap((section) =>
		getContentSectionManifest(section.id).map((item) => ({
			params: {
				section: section.id,
				slug: item.slug || 'index'
			}
		}))
	);

export const GET: APIRoute = ({ params }) => {
	const sectionParam = params.section ?? '';
	const section = getContentSectionByPathname(`/${sectionParam}`);
	if (!section) return new Response('Section not found', { status: 404 });

	const rawSlug = (params.slug ?? '').replace(/^\/+|\/+$/g, '');
	const slug = rawSlug === '' || rawSlug === 'index' ? '' : rawSlug;
	const metadata = getContentSectionMetadata(section.id, `/${section.id}${slug ? `/${slug}` : ''}`);
	if (!metadata) return new Response('Document not found', { status: 404 });

	return createOgImage({ kind: 'document', title: metadata.title, category: metadata.category });
};

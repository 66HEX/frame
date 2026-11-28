import { error } from '@sveltejs/kit';
import type { RequestHandler } from './$types';
import { createOgImage } from '$lib/seo/og-image';
import {
	getContentSectionMetadata,
	getContentSectionByPathname,
	getContentSectionManifest,
	contentSections
} from '$lib/content/sections';

export const prerender = true;

export const entries = () => {
	const result: { section: string; slug: string }[] = [];
	for (const section of contentSections) {
		const manifest = getContentSectionManifest(section.id);
		for (const item of manifest) {
			result.push({
				section: section.id,
				slug: item.slug || 'index'
			});
		}
	}
	return result;
};

export const GET: RequestHandler = ({ params }) => {
	const sectionParam = params.section;
	const section = getContentSectionByPathname(`/${sectionParam}`);
	if (!section) error(404, 'Section not found');

	const rawSlug = params.slug.replace(/^\/+|\/+$/g, '');
	const slug = rawSlug === '' || rawSlug === 'index' ? '' : rawSlug;
	const metadata = getContentSectionMetadata(section.id, `/${section.id}/${slug}`);
	if (!metadata) error(404, 'Document not found');

	return createOgImage({ kind: 'document', title: metadata.title, category: metadata.category });
};

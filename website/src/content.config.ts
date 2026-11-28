import { defineCollection } from 'astro:content';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';

function docsIdFromEntry(entry: string): string {
	const stripped = entry
		.replace(/\.(mdx|md)$/i, '')
		.split('/')
		.filter((segment) => !/^\([^)]+\)$/.test(segment))
		.join('/')
		.replace(/(?:^|\/)index$/, '');

	return stripped || 'index';
}

const docs = defineCollection({
	loader: glob({
		pattern: ['**/*.mdx', '!**/_meta.*'],
		base: './src/lib/site/content/docs',
		generateId: ({ entry }) => docsIdFromEntry(entry),
		retainBody: true
	}),
	schema: z.object({
		title: z.string(),
		description: z.string(),
		order: z.number().optional(),
		sidebar: z
			.object({
				label: z.string().optional(),
				hidden: z.boolean().optional()
			})
			.optional(),
		showPagination: z.boolean().optional(),
		group: z
			.object({
				label: z.string().optional(),
				order: z.number().optional()
			})
			.optional(),
		view: z
			.object({
				label: z.string().optional(),
				icon: z.string().optional(),
				order: z.number().optional(),
				layout: z.enum(['article', 'workspace']).optional(),
				ui: z.record(z.string(), z.unknown()).optional()
			})
			.optional(),
		data: z.record(z.string(), z.unknown()).optional()
	})
});

export const collections = { docs };

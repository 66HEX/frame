<script lang="ts">
	import * as Tooltip from '$lib/components/ui/tooltip';
	import { setSharedSidebarContext } from '$lib/components/ui/sidebar/context.svelte.js';
	import AppSidebar from '$lib/components/app-sidebar.svelte';
	import type { DocsNavigationGroup } from '$lib/content/docs';
	import type { ContentSectionConfig } from '$lib/content/types';
	import type { SectionUiConfig } from '$lib/site/content-ui';

	let {
		groups,
		section,
		sections,
		ui,
		pathname
	}: {
		groups: readonly DocsNavigationGroup[];
		section: ContentSectionConfig;
		sections: readonly ContentSectionConfig[];
		ui: SectionUiConfig;
		pathname: string;
	} = $props();

	setSharedSidebarContext();
</script>

<Tooltip.Provider delayDuration={350} skipDelayDuration={100}>
	<AppSidebar {groups} {section} {sections} {ui} {pathname} class="md:absolute md:h-full" />
</Tooltip.Provider>

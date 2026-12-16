<script lang="ts">
	import { onMount } from 'svelte';
	import * as Tooltip from '$lib/components/ui/tooltip';
	import { setSharedSidebarContext } from '$lib/components/ui/sidebar/context.svelte.js';
	import AppSidebar from '$lib/components/app-sidebar.svelte';
	import type { DocsNavigationGroup } from '$lib/content/docs';
	import type { ContentSectionConfig } from '$lib/content/types';
	import type { SectionUiConfig } from '$lib/site/content-ui';
	import { portalTarget } from '$lib/stores/portal-target.svelte';
	import { sharedSidebarStore } from '$lib/stores/sidebar.svelte';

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

	onMount(() => {
		portalTarget.init();
		const closeMobileSheet = () => {
			sharedSidebarStore.setOpenMobile(false);
		};
		document.addEventListener('astro:before-preparation', closeMobileSheet);
		return () => {
			document.removeEventListener('astro:before-preparation', closeMobileSheet);
		};
	});
</script>

<Tooltip.Provider delayDuration={350} skipDelayDuration={100}>
	<AppSidebar {groups} {section} {sections} {ui} {pathname} class="md:absolute md:h-full" />
</Tooltip.Provider>

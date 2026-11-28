<script lang="ts">
	import * as Tooltip from '$lib/components/ui/tooltip';
	import * as Sidebar from '$lib/components/ui/sidebar';
	import { setSharedSidebarContext } from '$lib/components/ui/sidebar/context.svelte.js';
	import { sharedSidebarStore } from '$lib/stores/sidebar.svelte';

	setSharedSidebarContext();
</script>

<svelte:window onkeydown={sharedSidebarStore.handleShortcutKeydown} />

<Tooltip.Provider delayDuration={350} skipDelayDuration={100}>
	<Sidebar.Trigger />
</Tooltip.Provider>

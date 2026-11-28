<script lang="ts">
	import { onMount, type ComponentProps } from 'svelte';
	import { siteConfig } from '$lib/site/site';
	import type { DocsNavigationGroup } from '$lib/content/docs';
	import SiteBrand from '$lib/components/layout/SiteBrand.svelte';
	import * as Sidebar from '$lib/components/ui/sidebar';
	import ViewSwitcher from './view-switcher.svelte';
	import type { ContentSectionConfig } from '$lib/content/types';
	import type { SectionUiConfig } from '$lib/site/content-ui';
	import { GitHubIcon } from '$lib/icons';
	import NavMain from './nav-main.svelte';

	type Props = ComponentProps<typeof Sidebar.Root> & {
		groups: readonly DocsNavigationGroup[];
		section: ContentSectionConfig;
		sections?: readonly ContentSectionConfig[];
		ui: SectionUiConfig;
		pathname?: string;
	};

	let {
		ref = $bindable(null),
		groups,
		section,
		sections = [],
		ui,
		pathname = '/',
		...restProps
	}: Props = $props();
	const sidebar = Sidebar.useSidebar();

	let currentLocation = $state(
		typeof window !== 'undefined' ? window.location.pathname : pathname
	);
	const currentPathname = $derived(normalizePathname(currentLocation));
	const navigationGroups = $derived(
		groups.map((group) => ({
			id: group.id,
			title: group.title,
			items: group.items.map((item) => ({
				title: item.title,
				url: item.href,
				isActive: currentPathname === normalizePathname(item.href)
			}))
		}))
	);

	onMount(() => {
		const handlePageLoad = () => {
			currentLocation = window.location.pathname;
			if (sidebar.isMobile) sidebar.setOpenMobile(false);
		};
		document.addEventListener('astro:page-load', handlePageLoad);
		return () => document.removeEventListener('astro:page-load', handlePageLoad);
	});

	function normalizePathname(value: string) {
		const normalized = value.replace(/\/+$/, '');
		return normalized || '/';
	}
</script>

<Sidebar.Root bind:ref {...restProps}>
	<Sidebar.Header>
		<Sidebar.Menu>
			<Sidebar.MenuItem>
				<Sidebar.MenuButton
					size="lg"
					class="hover:bg-transparent active:bg-transparent dark:hover:bg-transparent focus-visible:ring-ring/50"
					tooltipContent={siteConfig.name}
				>
					{#snippet child({ props })}
						<a {...props} href="/" aria-label="Frame home">
							<SiteBrand />
						</a>
					{/snippet}
				</Sidebar.MenuButton>
			</Sidebar.MenuItem>
		</Sidebar.Menu>
	</Sidebar.Header>

	<ViewSwitcher {section} {sections} />

	<Sidebar.Content
		style="mask-image: linear-gradient(to bottom, transparent, black 16px, black calc(100% - 16px), transparent); -webkit-mask-image: linear-gradient(to bottom, transparent, black 16px, black calc(100% - 16px), transparent);"
		class="overflow-hidden"
	>
		<NavMain groups={navigationGroups} label={ui.sidebar.navigationLabel} />
	</Sidebar.Content>
	{#if ui.sidebar.showRepositoryLink && siteConfig.links.github}
		<Sidebar.Footer>
			<Sidebar.Menu>
				<Sidebar.MenuItem>
					<Sidebar.MenuButton>
						{#snippet child({ props })}
							<a
								{...props}
								href={siteConfig.links.github}
								target="_blank"
								rel="noopener noreferrer"
							>
								<GitHubIcon size={18} aria-hidden="true" />
								<span>{ui.sidebar.repositoryLabel}</span>
								<span class="sr-only">{ui.pageActions.newTabHint}</span>
							</a>
						{/snippet}
					</Sidebar.MenuButton>
				</Sidebar.MenuItem>
			</Sidebar.Menu>
		</Sidebar.Footer>
	{/if}
</Sidebar.Root>

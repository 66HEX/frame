<script lang="ts">
	import { onMount } from 'svelte';
	import type { ContentSectionConfig } from '$lib/content/types';
	import { contentUiDefaults } from '$lib/site/content-ui';
	import { BookOpenIcon, CheckIcon, ChevronExpandYIcon, type IconComponent } from '$lib/icons';
	import * as DropdownMenu from '$lib/components/ui/dropdown-menu';
	import { Button } from '$lib/components/ui/button';

	let {
		section,
		sections = []
	}: {
		section: ContentSectionConfig;
		sections?: readonly ContentSectionConfig[];
	} = $props();
	const label = contentUiDefaults.shell.viewSwitcherLabel;
	let hydrated = $state(false);
	onMount(() => {
		hydrated = true;
	});

	const sectionIcons: Record<string, IconComponent> = {
		BookOpenIcon
	};
</script>

{#if sections.length > 1}
	{@const CurrentIcon = sectionIcons[section.iconName] ?? BookOpenIcon}
	<div class="mx-2 mb-2" data-view-switcher>
		<DropdownMenu.Root>
			<DropdownMenu.Trigger>
				{#snippet child({ props })}
					<Button
						{...props}
						variant="outline"
						disabled={!hydrated}
						class="w-full"
						aria-label={`${label}: ${section.label}`}
					>
						<CurrentIcon size={18} aria-hidden="true" />
						<span class="min-w-0 flex-1 truncate text-start">{section.label}</span>
						<ChevronExpandYIcon size={18} class="text-muted-foreground" aria-hidden="true" />
					</Button>
				{/snippet}
			</DropdownMenu.Trigger>
			<DropdownMenu.Content align="start" sideOffset={6} class="min-w-56">
				<DropdownMenu.Group>
					<DropdownMenu.GroupHeading class="sr-only">{label}</DropdownMenu.GroupHeading>
					{#each sections as view (view.id)}
						{@const ViewIcon = sectionIcons[view.iconName] ?? BookOpenIcon}
						<DropdownMenu.Item>
							{#snippet child({ props })}
								<a
									{...props}
									href={`/${view.id}`}
									aria-current={view.id === section.id ? 'page' : undefined}
								>
									<ViewIcon size={18} aria-hidden="true" />
									<span class="min-w-0 flex-1">
										<span class="block font-medium">{view.label}</span>
									</span>
									{#if view.id === section.id}<CheckIcon size={16} aria-hidden="true" />{/if}
								</a>
							{/snippet}
						</DropdownMenu.Item>
					{/each}
				</DropdownMenu.Group>
			</DropdownMenu.Content>
		</DropdownMenu.Root>
	</div>
{/if}

<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/design-development/18px_database.svg
Source SVG SHA-256: 9b67c3b831b4671e5010aa2036debfd45dfb8d24526fd6650c98c15166f33076
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<ellipse
		cx="9"
		cy="4.25"
		rx="6.25"
		ry="2.25"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</ellipse>
	<path
		d="M2.75,4.25V13.75c0,1.243,2.798,2.25,6.25,2.25s6.25-1.007,6.25-2.25V4.25"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</path>
	<path
		d="M2.75,9c0,1.243,2.798,2.25,6.25,2.25s6.25-1.007,6.25-2.25"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</path>
</IconRoot>

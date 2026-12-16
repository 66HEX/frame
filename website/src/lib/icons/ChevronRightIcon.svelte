<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/arrows/18px_chevron-right.svg
Source SVG SHA-256: 6dd46bebed8be25230a4c9a75751accf1ab8857804adcd6c0bcec5122c932e31
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<polyline
		points="6.5 2.75 12.75 9 6.5 15.25"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</polyline>
</IconRoot>

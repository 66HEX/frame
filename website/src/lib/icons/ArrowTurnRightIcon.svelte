<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/arrows/18px_arrow-turn-right-2.svg
Source SVG SHA-256: a4dddb1ea8a42d60c846789f31e48d864778ecedd5984f4b8f8075ef9cb758f1
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<path
		d="M15.25,9.75H4.75c-1.105,0-2-.895-2-2V3.75"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
		data-color="color-2"
	>
	</path>
	<polyline
		points="11 5.5 15.25 9.75 11 14"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</polyline>
</IconRoot>

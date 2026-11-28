<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/arrows/18px_chevron-up.svg
Source SVG SHA-256: 18fe0ba846fbd2e916143e0b519047df27abd983ee8e8caefaef4caaecfe12d5
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<polyline
		points="2.75 11.5 9 5.25 15.25 11.5"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</polyline>
</IconRoot>

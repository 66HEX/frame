<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/ui-layout/18px_menu-2.svg
Source SVG SHA-256: 8f4ac2a79b2cd7742a4e2835d99acca969cf7e0423af3b90781a54d06da98e5a
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<line
		x1="1.75"
		y1="5.75"
		x2="16.25"
		y2="5.75"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</line>
	<line
		x1="1.75"
		y1="12.25"
		x2="16.25"
		y2="12.25"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
		data-color="color-2"
	>
	</line>
</IconRoot>

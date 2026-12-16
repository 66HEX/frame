<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/ui-layout/18px_table-rows.svg
Source SVG SHA-256: cea833f670f2c2f2c581ba4cfc58b14b12c5477aa1bb87128d05e4b088eed24f
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<line
		x1="15.25"
		y1="9"
		x2="2.75"
		y2="9"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
		data-color="color-2"
	>
	</line>
	<rect
		x="2.75"
		y="2.75"
		width="12.5"
		height="12.5"
		rx="2"
		ry="2"
		transform="translate(18) rotate(90)"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</rect>
</IconRoot>

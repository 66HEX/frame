<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/photography-video/18px_dark-light.svg
Source SVG SHA-256: f894c05858a2f0bd933e7aa5fb6a0f3f4a438d06994070fbac288d80d258a3bc
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<path
		d="M9,6v6c1.657,0,3-1.343,3-3s-1.343-3-3-3Z"
		fill="currentColor"
		data-color="color-2"
		data-stroke="none"
	>
	</path>
	<path
		d="M9,12c-1.657,0-3-1.343-3-3s1.343-3,3-3V1.75C4.996,1.75,1.75,4.996,1.75,9s3.246,7.25,7.25,7.25v-4.25Z"
		fill="currentColor"
		data-color="color-2"
		data-stroke="none"
	>
	</path>
	<circle
		cx="9"
		cy="9"
		r="7.25"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</circle>
</IconRoot>

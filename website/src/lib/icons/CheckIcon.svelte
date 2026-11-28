<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/ui-layout/18px_check.svg
Source SVG SHA-256: aec772ada908cc936b55535fd94177b94b9a8a68cd850070192a1af737aa1a00
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<polyline
		points="2.75 9.25 6.75 14.25 15.25 3.75"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</polyline>
</IconRoot>

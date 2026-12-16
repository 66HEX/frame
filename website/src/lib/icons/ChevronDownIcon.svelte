<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/arrows/18px_chevron-down.svg
Source SVG SHA-256: 99a1ada9119158bc7d7d2ac2b70300f35f79cd50848c3f755a5dd2020c193a71
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<polyline
		points="15.25 6.5 9 12.75 2.75 6.5"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</polyline>
</IconRoot>

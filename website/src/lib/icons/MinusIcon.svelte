<!--
Source: Nucleo UI 1.9.0, Outline (outline), 18px
Original file: outline/ui-layout/18px_minus.svg
Source SVG SHA-256: ff6b3ad9dafa99c1811696376ed09f7af6da06b8fb68157dc791516e699d244f
https://nucleoapp.com/
-->
<script lang="ts">
	import IconRoot from './IconRoot.svelte';
	import type { IconProps } from './types';

	let { ...props }: IconProps = $props();
</script>

<IconRoot {...props}>
	<line
		x1="3.25"
		y1="9"
		x2="14.75"
		y2="9"
		fill="none"
		stroke="currentColor"
		stroke-linecap="round"
		stroke-linejoin="round"
		stroke-width="1.5"
	>
	</line>
</IconRoot>

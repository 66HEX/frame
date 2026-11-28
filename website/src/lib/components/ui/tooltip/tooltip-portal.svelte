<script lang="ts">
	import { Tooltip as TooltipPrimitive } from 'bits-ui';
	import { usePortalTo } from '$lib/stores/portal-target.svelte';

	let { to, ...restProps }: TooltipPrimitive.PortalProps = $props();
	const resolvedTo = usePortalTo(() => to);
</script>

<TooltipPrimitive.Portal to={resolvedTo()} {...restProps} />

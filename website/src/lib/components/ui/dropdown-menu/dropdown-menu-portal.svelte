<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from 'bits-ui';
	import { usePortalTo } from '$lib/stores/portal-target.svelte';

	let { to, ...restProps }: DropdownMenuPrimitive.PortalProps = $props();
	const resolvedTo = usePortalTo(() => to);
</script>

<DropdownMenuPrimitive.Portal to={resolvedTo()} {...restProps} />

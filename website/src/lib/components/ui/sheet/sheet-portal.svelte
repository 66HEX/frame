<script lang="ts">
	import { Dialog as SheetPrimitive } from "bits-ui";
	import { usePortalTo } from "$lib/stores/portal-target.svelte";

	let { to, ...restProps }: SheetPrimitive.PortalProps = $props();
	const resolvedTo = usePortalTo(() => to);
</script>

<SheetPrimitive.Portal to={resolvedTo()} {...restProps} />

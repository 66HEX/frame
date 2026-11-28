<script lang="ts">
	import { Select as SelectPrimitive } from "bits-ui";
	import { usePortalTo } from "$lib/stores/portal-target.svelte";

	let { to, ...restProps }: SelectPrimitive.PortalProps = $props();
	const resolvedTo = usePortalTo(() => to);
</script>

<SelectPrimitive.Portal to={resolvedTo()} {...restProps} />

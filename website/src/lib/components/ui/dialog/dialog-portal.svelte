<script lang="ts">
	import { Dialog as DialogPrimitive } from 'bits-ui';
	import { usePortalTo } from '$lib/stores/portal-target.svelte';

	let { to, ...restProps }: DialogPrimitive.PortalProps = $props();
	const resolvedTo = usePortalTo(() => to);
</script>

<DialogPrimitive.Portal to={resolvedTo()} {...restProps} />

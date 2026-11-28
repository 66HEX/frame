<script lang="ts">
	import * as Accordion from '$lib/components/ui/accordion';
	import { faqItems } from '../../data/content';
</script>

<Accordion.Root type="multiple">
	{#each faqItems as item (item.question)}
		<Accordion.Item value={item.question} class="py-1.5">
			<Accordion.Trigger>
				<span class="text-regular font-medium">{item.question}</span>
			</Accordion.Trigger>
			<Accordion.Content>
				<p class="text-small text-pretty text-muted-foreground">{item.answer}</p>
			</Accordion.Content>
		</Accordion.Item>
	{/each}
</Accordion.Root>

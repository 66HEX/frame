import { flushSync, onMount } from 'svelte';

export type PortalTarget = Element | string;

/**
 * Tracks the active `document.body` across Astro ClientRouter swaps so
 * portaled primitives inside persisted islands never target a detached body.
 */
class PortalTargetStore {
	current = $state<PortalTarget>('body');
	swapping = $state(false);
	navigating = $state(false);
	#initialized = false;
	#activeSignal: AbortSignal | undefined;

	constructor() {
		if (typeof document !== 'undefined') {
			this.init();
		}
	}

	init() {
		if (typeof document === 'undefined') return;
		if (document.body) {
			this.current = document.body;
		}
		if (this.#initialized) return;
		this.#initialized = true;

		document.addEventListener('astro:before-preparation', (event) => {
			const signal = (event as Event & { signal?: AbortSignal }).signal;
			this.#activeSignal = signal;
			this.navigating = true;
			signal?.addEventListener(
				'abort',
				() => {
					if (this.#activeSignal === signal) {
						this.navigating = false;
					}
				},
				{ once: true }
			);
		});

		document.addEventListener('astro:before-swap', () => {
			// Unmount open or closing overlays before Astro swaps document.body so
			// ScrollLock and FocusScope tear down against the live body first.
			flushSync(() => {
				this.swapping = true;
			});
		});

		document.addEventListener('astro:after-swap', () => {
			this.current = document.body ?? 'body';
			this.swapping = false;
		});

		document.addEventListener('astro:page-load', () => {
			this.#activeSignal = undefined;
			this.navigating = false;
		});
	}
}

export const portalTarget = new PortalTargetStore();

/**
 * Returns a reactive portal target getter that preserves explicit `to` overrides
 * and otherwise follows the active `document.body` across view transitions.
 */
export function usePortalTo(getTo: () => PortalTarget | undefined): () => PortalTarget {
	onMount(() => {
		portalTarget.init();
	});
	return () => getTo() ?? portalTarget.current;
}

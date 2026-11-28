import { IsMobile } from '$lib/hooks/is-mobile.svelte.js';
import {
	SIDEBAR_COOKIE_MAX_AGE,
	SIDEBAR_COOKIE_NAME
} from '$lib/components/ui/sidebar/constants.js';
import { keyboardShortcuts, matchesKeyboardShortcut } from '$lib/site/keyboard-shortcuts';

function readInitialOpenState(): boolean {
	if (typeof document === 'undefined') return true;
	const match = document.cookie
		.split('; ')
		.find((entry) => entry.startsWith(`${SIDEBAR_COOKIE_NAME}=`));
	if (!match) return true;
	return match.split('=')[1] !== 'false';
}

class SharedSidebarStore {
	open = $state(readInitialOpenState());
	openMobile = $state(false);
	#isMobile = new IsMobile();
	state = $derived.by(() => (this.open ? ('expanded' as const) : ('collapsed' as const)));

	get isMobile() {
		return this.#isMobile.current;
	}

	setOpen = (value: boolean) => {
		this.open = value;
		if (typeof document !== 'undefined') {
			document.cookie = `${SIDEBAR_COOKIE_NAME}=${value}; path=/; max-age=${SIDEBAR_COOKIE_MAX_AGE}`;
		}
	};

	setOpenMobile = (value: boolean) => {
		this.openMobile = value;
	};

	toggle = () => {
		return this.#isMobile.current
			? (this.openMobile = !this.openMobile)
			: this.setOpen(!this.open);
	};

	handleShortcutKeydown = (event: KeyboardEvent) => {
		if (matchesKeyboardShortcut(event, keyboardShortcuts.sidebar)) {
			event.preventDefault();
			this.toggle();
		}
	};
}

export const sharedSidebarStore = new SharedSidebarStore();

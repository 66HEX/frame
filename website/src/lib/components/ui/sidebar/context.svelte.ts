import { getContext, setContext } from 'svelte';
import { IsMobile } from '$lib/hooks/is-mobile.svelte.js';
import { keyboardShortcuts, matchesKeyboardShortcut } from '$lib/site/keyboard-shortcuts';
import { sharedSidebarStore } from '$lib/stores/sidebar.svelte';

type Getter<T> = () => T;

export type SidebarStateProps = {
	open: Getter<boolean>;
	setOpen: (open: boolean) => void;
};

export type SidebarController = {
	readonly open: boolean;
	readonly openMobile: boolean;
	readonly state: 'expanded' | 'collapsed';
	readonly isMobile: boolean;
	setOpen: (open: boolean) => void;
	setOpenMobile: (value: boolean) => void;
	toggle: () => void;
	handleShortcutKeydown: (e: KeyboardEvent) => void;
};

class SidebarState implements SidebarController {
	readonly props: SidebarStateProps;
	open = $derived.by(() => this.props.open());
	openMobile = $state(false);
	setOpen: SidebarStateProps['setOpen'];
	#isMobile: IsMobile;
	state: 'expanded' | 'collapsed' = $derived.by(() => (this.open ? 'expanded' : 'collapsed'));

	constructor(props: SidebarStateProps) {
		this.setOpen = props.setOpen;
		this.#isMobile = new IsMobile();
		this.props = props;
	}

	get isMobile() {
		return this.#isMobile.current;
	}

	handleShortcutKeydown = (e: KeyboardEvent) => {
		if (matchesKeyboardShortcut(e, keyboardShortcuts.sidebar)) {
			e.preventDefault();
			this.toggle();
		}
	};

	setOpenMobile = (value: boolean) => {
		this.openMobile = value;
	};

	toggle = () => {
		return this.#isMobile.current ? (this.openMobile = !this.openMobile) : this.setOpen(!this.open);
	};
}

const SYMBOL_KEY = 'scn-sidebar';

export function setSidebar(props: SidebarStateProps): SidebarController {
	return setContext(Symbol.for(SYMBOL_KEY), new SidebarState(props));
}

export function setSharedSidebarContext(): SidebarController {
	return setContext(Symbol.for(SYMBOL_KEY), sharedSidebarStore);
}

export function useSidebar(): SidebarController {
	return getContext<SidebarController | undefined>(Symbol.for(SYMBOL_KEY)) ?? sharedSidebarStore;
}

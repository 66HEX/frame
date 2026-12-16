/// <reference types="astro/client" />

declare module '*.svg?raw' {
	const content: string;
	export default content;
}

declare module '*.svelte?raw' {
	const content: string;
	export default content;
}

declare module '*.ts?raw' {
	const content: string;
	export default content;
}

declare module '*.wgsl?raw' {
	const content: string;
	export default content;
}

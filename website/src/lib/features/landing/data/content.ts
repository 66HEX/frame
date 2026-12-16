export const githubUrl = 'https://github.com/66HEX/frame';
export const releaseUrl = `${githubUrl}/releases/latest`;
export const navigation = [
	{ label: 'Features', href: '/#features' },
	{ label: 'Workflow', href: '/#workflow' },
	{ label: 'Documentation', href: '/docs' }
];
export const downloads = [
	{
		name: 'macOS',
		description: 'For Apple Silicon and Intel Macs.',
		options: [
			{ label: 'Apple Silicon', file: 'Frame-aarch64.dmg' },
			{ label: 'Intel', file: 'Frame-x86_64.dmg' }
		]
	},
	{
		name: 'Windows',
		description: 'For 64-bit Windows PCs.',
		options: [{ label: 'Download for Windows', file: 'Frame-x86_64.exe' }]
	},
	{
		name: 'Linux',
		description: 'AppImage for x64 and ARM64.',
		options: [
			{ label: 'x64', file: 'Frame-x86_64.AppImage' },
			{ label: 'ARM64', file: 'Frame-aarch64.AppImage' }
		]
	}
];
export const faqItems = [
	{
		question: 'Is Frame free?',
		answer:
			'Yes. Frame is free and open source under the GPLv3 license. You can use it, inspect the source, and contribute on GitHub.'
	},
	{
		question: 'Do my files leave my computer?',
		answer:
			'Media conversion runs locally with FFmpeg. Your files are not uploaded to a conversion service. Frame connects to GitHub when checking for application updates.'
	},
	{
		question: 'Do I need to install FFmpeg?',
		answer:
			'No. The desktop packages include the media libraries Frame needs. Flatpak and Nix provide them through their own packages.'
	},
	{
		question: 'Can I convert several files at once?',
		answer:
			'Yes. Add files to the queue, choose a preset or adjust each file’s output settings, select an output folder, and start the checked items. You can set the maximum number of concurrent conversions in Settings.'
	},
	{
		question: 'Does Frame support hardware encoding?',
		answer:
			'Yes. Frame supports VideoToolbox on macOS, NVIDIA NVENC and AMD AMF on Windows, and VA-API on Linux. Available codecs depend on your GPU and driver.'
	}
];

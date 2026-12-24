appearance-language = Language
appearance-language-system = System

recovery-loading = Loading saved queue…
recovery-checking = Checking the previous workspace.
recovery-title = Restore prepared queue?
# $count is the number of prepared files. Later is the button label.
recovery-description =
    { $count ->
        [one] 1 prepared file
       *[other] { $count } prepared files
    } can be restored. Conversions will not start automatically. Later keeps this queue for the next start; new changes will not be saved for recovery.
recovery-unavailable = Queue recovery unavailable
recovery-cancel = Cancel
recovery-restore = Restore queue
recovery-discard = Discard queue
recovery-later = Later
recovery-continue = Continue
recovery-close = Close recovery dialog

settings-title = Settings
settings-close = Close settings
appearance-title = Appearance
appearance-theme = Theme
appearance-dark = Dark
appearance-light = Light
appearance-scale = UI scale
appearance-hint = Changes the color theme and size of the complete interface.

conversions-title = Conversions
conversions-folder = Output folder
conversions-no-folder = No folder selected
conversions-choose-folder = Choose default output folder
conversions-folder-title = Choose Default Output Folder
conversions-change-folder = Change default output folder
conversions-parallel = Parallel conversions
conversions-limit = Maximum concurrent conversions
conversions-hint = Maximum number of files Frame converts at once.
conversions-invalid-limit = Enter a whole number greater than zero.
conversions-error = { $detail }
settings-save-error = Failed to save settings: { $detail }
settings-apply = Apply

presets-title = Presets
presets-source-audio = Enable source audio
presets-source-audio-hint = New presets select the first audio track if none is selected.

updates-title = Updates
updates-auto = Check automatically
updates-auto-hint = Frame checks for signed releases in the background.
updates-check = Check now
updates-idle = No update check is running.
updates-checking = Checking for updates...
updates-current = Frame is up to date.
updates-available = Frame { $version } is available.
updates-downloading = Downloading Frame { $version }...
updates-downloading-percent = Downloading Frame { $version }: { $percent }%
updates-wait = Finish or cancel active conversions and frame exports before installing the update.
updates-ready = Frame { $version } is ready to install.
updates-installing = Installing update and restarting...
updates-error = { $detail }
updates-disabled = { $detail }
updates-qa = Updates are disabled in this QA build.
updates-flatpak = This Flatpak build is managed by Flatpak. Install updates through Flatpak or Flathub.
updates-appimage = This AppImage build is updated by AppImage update tools. Use AppImageUpdate, AppImageLauncher, Gear Lever, or AppManager.
updates-progress-unknown = Download progress unknown
updates-progress = Update download progress
updates-received-percent = { $received } of { $total } ({ $percent }%)
updates-received-total = { $received } of { $total }
updates-received = { $received } downloaded
updates-download = Download
updates-skip = Skip
updates-install = Install and restart

welcome-title = Open media to start
welcome-subtitle = Convert video, audio, and images.
welcome-file = Open file
welcome-folder = Open folder
welcome-drop = Or drop files here
queue-selection-hint = Select an item from the queue to access configuration
queue-drop = Drop to add files
queue-select-all = Select all files for conversion
queue-name = Name
queue-size = Size
queue-target = Target
queue-state = State
queue-actions = Actions
queue-label = File queue
queue-navigation = Use Up and Down to select a file; Space toggles its conversion selection.
queue-empty = Drop files or use Add Source
queue-stats = Show encoding statistics
queue-pause = Pause conversion
queue-resume = Resume conversion
queue-again = Convert again
queue-cancel = Cancel conversion
queue-remove = Remove file
queue-result-open = Open result
queue-result-reveal = Show result in folder
queue-select-file = Select { $name } for conversion
queue-ready = ready
queue-queued = queued
queue-error = error
queue-idle = idle
queue-add = Add source
import-title = Add Source
import-folder = Open Folder
import-media = Media Files
import-videos = Videos
import-audio = Audio
import-images = Images
result-not-file = Result is not a file
result-not-found = Result file not found
result-unavailable = Unable to access result
result-not-file-hint = The saved result path is no longer a file:
result-not-found-hint = The result may have been moved or deleted:
result-retry = Choose Convert again to create a new result.
result-access-hint = Unable to access { $path }: { $error }
result-check = Check that the drive is available and you have permission to open the file.

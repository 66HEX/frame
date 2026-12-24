appearance-language = Язык
appearance-language-system = Системный

recovery-loading = Загрузка сохранённой очереди…
recovery-checking = Проверяем предыдущий сеанс.
recovery-title = Восстановить подготовленную очередь?
# $count — число подготовленных файлов. «Позже» — надпись на кнопке.
recovery-description =
    Можно восстановить { $count ->
        [one] { $count } подготовленный файл
        [few] { $count } подготовленных файла
        [many] { $count } подготовленных файлов
       *[other] { $count } подготовленного файла
    }. Преобразование не начнётся автоматически. Если нажать «Позже», очередь сохранится до следующего запуска, а новые изменения восстановить не удастся.
recovery-unavailable = Восстановление очереди недоступно
recovery-cancel = Отмена
recovery-restore = Восстановить очередь
recovery-discard = Удалить очередь
recovery-later = Позже
recovery-continue = Продолжить
recovery-close = Закрыть окно восстановления

settings-title = Настройки
settings-close = Закрыть настройки
appearance-title = Внешний вид
appearance-theme = Тема
appearance-dark = Тёмная
appearance-light = Светлая
appearance-scale = Масштаб
appearance-hint = Тема и масштаб применяются ко всему интерфейсу.

conversions-title = Преобразование
conversions-folder = Папка для сохранения
conversions-no-folder = Папка не выбрана
conversions-choose-folder = Выбрать папку по умолчанию
conversions-folder-title = Выберите папку для сохранения по умолчанию
conversions-change-folder = Сменить папку по умолчанию
conversions-parallel = Параллельные задачи
conversions-limit = Максимум одновременных преобразований
conversions-hint = Сколько файлов можно обрабатывать одновременно.
conversions-invalid-limit = Введите целое число больше нуля.
conversions-error = Не удалось изменить число задач. { $detail }
settings-save-error = Не удалось сохранить настройки: { $detail }
settings-apply = Применить

presets-title = Пресеты
presets-source-audio = Включать исходный звук
presets-source-audio-hint = Если аудиодорожка не выбрана, новые пресеты используют первую.

updates-title = Обновления
updates-auto = Проверять автоматически
updates-auto-hint = Фоновый поиск подписанных обновлений.
updates-check = Проверить сейчас
updates-idle = Проверка не запущена.
updates-checking = Поиск обновлений…
updates-current = Установлена последняя версия Frame.
updates-available = Доступна версия Frame { $version }.
updates-downloading = Загрузка Frame { $version }…
updates-downloading-percent = Загрузка Frame { $version }: { $percent }%
updates-wait = Перед установкой обновления завершите или отмените преобразование файлов и экспорт кадров.
updates-ready = Версия Frame { $version } готова к установке.
updates-installing = Установка обновления и перезапуск…
updates-error = Ошибка обновления: { $detail }
updates-disabled = Обновления отключены. { $detail }
updates-qa = В этой тестовой сборке обновления отключены.
updates-flatpak = Эта сборка управляется Flatpak. Устанавливайте обновления через Flatpak или Flathub.
updates-appimage = Эта сборка обновляется с помощью инструментов AppImage. Используйте AppImageUpdate, AppImageLauncher, Gear Lever или AppManager.
updates-progress-unknown = Прогресс загрузки неизвестен
updates-progress = Прогресс загрузки обновления
updates-received-percent = { $received } из { $total } ({ $percent }%)
updates-received-total = { $received } из { $total }
updates-received = Скачано { $received }
updates-download = Скачать
updates-skip = Пропустить
updates-install = Установить и перезапустить

welcome-title = Откройте медиафайл
welcome-subtitle = Преобразуйте видео, аудио и изображения.
welcome-file = Открыть файл
welcome-folder = Открыть папку
welcome-drop = Или перетащите файлы сюда
queue-selection-hint = Чтобы настроить преобразование, выберите файл в очереди
queue-drop = Отпустите, чтобы добавить файлы
queue-select-all = Выбрать все файлы для преобразования
queue-name = Имя
queue-size = Размер
queue-target = Формат
queue-state = Статус
queue-actions = Действия
queue-label = Очередь файлов
queue-navigation = Выберите файл стрелками вверх и вниз. Пробел добавляет или убирает отметку для преобразования.
queue-empty = Перетащите файлы или добавьте источник
queue-stats = Показать статистику кодирования
queue-pause = Приостановить преобразование
queue-resume = Продолжить преобразование
queue-again = Преобразовать снова
queue-cancel = Отменить преобразование
queue-remove = Убрать файл
queue-result-open = Открыть результат
queue-result-reveal = Показать результат в папке
queue-select-file = Выбрать файл «{ $name }» для преобразования
queue-ready = готово
queue-queued = в очереди
queue-error = ошибка
queue-idle = ожидание
queue-add = Добавить источник
import-title = Добавить источник
import-folder = Открыть папку
import-media = Медиафайлы
import-videos = Видео
import-audio = Аудио
import-images = Изображения
result-not-file = Результат не является файлом
result-not-found = Файл результата не найден
result-unavailable = Не удалось открыть результат
result-not-file-hint = Сохранённый путь больше не указывает на файл:
result-not-found-hint = Возможно, файл был перемещён или удалён:
result-retry = Чтобы создать новый файл, выберите «Преобразовать снова».
result-access-hint = Не удалось открыть { $path }: { $error }
result-check = Убедитесь, что диск подключён и у вас есть права на открытие файла.

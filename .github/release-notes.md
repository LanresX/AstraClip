### What's new

- Added a separate Exported section in the sidebar. Exported MP4 videos are now saved to the Exported subfolder inside your clips folder, and the folder button switches between clips and exports.
- Thumbnails in the library and recording notifications now appear faster without polling delays.
- External MKV clips with other audio formats can now be previewed and exported to MP4.

### Fixes

- Fixed closing AstraClip while a clip is saving, a recording is finishing, or an MP4 is exporting so files no longer get cut short.
- Fixed replay clips recorded in MP4 format showing up in Exported instead of Clips.
- Fixed the player dialog getting stuck if a file was deleted or moved before opening or exporting, and fixed gallery thumbnails stopping on missing files.
- Fixed the mute button on the video player not working on single-track MP4 files, and fixed brief audio leaks on tracks muted from the start.
- Fixed Ctrl + Z undo not working on Russian keyboard layouts, Space double-toggling play/pause when the video player is focused, selection dragging stalling during zoomed auto-scroll, and stuck panning after middle-click drag.
- Fixed apps that started playing sound mid-recording losing their track names when AstraClip is closed during an active recording.
- Fixed startup failing when a custom storage folder is disconnected or unavailable: AstraClip now falls back to the default folder with a warning.
- Fixed GPU auto-selection preferring integrated AMD graphics over a discrete NVIDIA card on hybrid systems.
- Fixed the save sound falling back to the wrong audio device on some audio drivers.
- Fixed favorites and saved edits colliding between files with the same name in Clips and Exported.
- Fixed untitled track names staying in the previous language after switching between RU and EN, and fixed chapter titles overwriting the last audio track name.
- Fixed Settings closing and discarding edits when a custom folder path is invalid, fixed blank display selection when a saved monitor is disconnected, and fixed hotkey conflict hints staying visible after fixing the key.
- Fixed single-instance launch un-maximizing an already open window, fixed minimum window size scaling at high Windows DPI, and prevented leftover background processes after stopping capture.

<details>
<summary><b>Русский</b></summary>

### Что нового

- В боковой панели появился отдельный раздел «Экспортированные». Экспортированные MP4 теперь сохраняются в папку Exported внутри папки клипов, а кнопка папки переключается между клипами и экспортами.
- Превью в библиотеке и уведомления о сохранении теперь появляются быстрее без лишних задержек.
- Внешние файлы MKV с другими форматами звука теперь открываются в предпросмотре и экспортируются в MP4.

### Исправления

- Исправлено закрытие AstraClip во время сохранения клипа, завершения записи или экспорта MP4: теперь программа ждёт завершения и не портит файлы.
- Исправлена ошибка, из-за которой откаты, записанные в формате MP4, попадали в «Экспортированные» вместо «Клипов».
- Исправлено зависание окна редактора, если файл успели удалить или переместить до открытия или экспорта, а также остановка загрузки превью в галерее.
- Исправлена кнопка отключения звука в плеере для однодорожечных MP4 и короткое проскакивание звука на дорожках, вырезанных с самого начала.
- Исправлена отмена по Ctrl + Z на русской раскладке, двойное срабатывание пробела при фокусе на видео, зависание перетаскивания выделения при автопрокрутке в масштабе и залипание прокрутки средней кнопкой мыши.
- Исправлена потеря названий дорожек у приложений, которые начали играть звук в середине записи, если закрыть AstraClip во время активной записи.
- Исправлен сбой запуска, если выбранная папка хранения отключена или недоступна: теперь AstraClip переключается на папку по умолчанию и показывает предупреждение.
- Исправлен автовыбор видеокарты на системах со встроенной графикой AMD и дискретной картой NVIDIA.
- Исправлен вывод сигнала сохранения на некоторых звуковых драйверах, где звук уходил не на устройство игры.
- Исправлено пересечение избранного и сохранённых правок у файлов с одинаковым именем в «Клипах» и «Экспортированных».
- Исправлены названия безымянных дорожек после смены языка между RU и EN, а также перезапись имени последней дорожки названием главы из файла.
- Исправлено закрытие настроек с потерей правок при неверном пути к папке, пустой список экрана при отключённом сохранённом мониторе и зависшее предупреждение о совпадении клавиш после исправления.
- Исправлен повторный запуск программы, который сворачивал развёрнутое окно, исправлен минимальный размер окна при высоком масштабе Windows и устранены зависшие фоновые процессы после остановки захвата.

</details>

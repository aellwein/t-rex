### Title
title = Облік часу

### Navigation
nav-calendar = Календар
nav-projects = Проєкти
nav-absences = Відсутності
nav-settings = Налаштування

### Common
loading = Завантаження…
loading-failed = Не вдалося завантажити дані
save-failed = Не вдалося зберегти
delete-failed = Не вдалося видалити
save = Зберегти
add = Додати
edit = Редагувати
delete = Видалити
cancel = Скасувати
name = Назва
color = Колір
archived = В архіві
paid = Оплачувана

### Projects
projects-title = Проєкти
no-projects = Проєктів поки немає.

### Absences
absences-title = Види відсутності
no-absences = Видів відсутності поки немає.

### Settings
settings-title = Налаштування
theme-label = Тема
theme-system = Системна
language-system = Системна
language-label = Мова
daily-hours-label = Робочих годин на день
invalid-hours = Введіть кількість годин від 0 до 24.
settings-saved = Налаштування збережено

### week days
Monday = Пн
Tuesday = Вт
Wednesday = Ср
Thursday = Чт
Friday = Пт
Saturday = Сб
Sunday = Нд

### Months
January = Січень
February = Лютий
March = Березень
April = Квітень
May = Травень
June = Червень
July = Липень
August = Серпень
September = Вересень
October = Жовтень
November = Листопад
December = Грудень

###
jump-to-current-day = Перейти до сьогодні

### Time recording and overview
record-title = Запис часу
record-start = Початок
record-end = Кінець
record-duration = Тривалість
unit-minutes = Хвилини
unit-hours = Години
record-target = Проєкт або відсутність
record-choose = Виберіть…
record-added = Запис часу додано
records-of-day = Записи цього дня
no-records = За цей день записів часу немає.
has-records = Є записи часу
overview-title = Огляд
overview-day = День
overview-month = Місяць
overview-projects = Проєкти
overview-absences = Відсутності
err-start-missing = Введіть час початку.
err-start-invalid = Час початку має виглядати так: 09:30.
err-end-invalid = Час кінця має виглядати так: 17:00.
err-duration-missing = Введіть час кінця або тривалість.
err-duration-invalid = Тривалість має бути додатним числом.
err-end-before-start = Кінець має бути після початку.
err-duration-mismatch = Час кінця і тривалість не збігаються.
err-past-midnight = Запис часу має закінчуватися в той самий день.
err-overlap = Цей запис перетинається з іншим записом часу за цей день.
err-target-missing = Виберіть проєкт або відсутність.
record-updated = Запис часу оновлено
settings-show-email = Показувати в заголовку мою електронну пошту (за замовчуванням: моє ім’я)
settings-break-label = Неоплачувана перерва на один запис часу, у хвилинах (за замовчуванням 45)
record-break = Перерва
err-break-invalid = Перерва має бути кількістю хвилин від 0 до 1440.

### Reports
nav-reports = Звіти
report-title = Звіти
report-by-project = За проєктом
report-by-month = За місяцем
report-by-year = За роком
report-export-pdf = Експортувати в PDF
report-empty = Записів часу поки немає.
report-work = Робота
report-absences = Відсутності
report-break = Перерва (неоплачувана)
report-total = Разом
report-period = Місяць
report-line = Проєкт / відсутність
err-break-too-long = Перерва довша за час від початку до кінця.
record-now = Зараз
settings-carry-over-label = Перенесені понаднормові, Г:ХВ, можуть бути від’ємними (наприклад -1:30 або +12:00)
invalid-carry-over = Введіть перенесені понаднормові у форматі Г:ХВ, наприклад +12:30 або -1:45.
report-carry-over = Перенесення
report-work-period = Робота за період
report-balance = Накопичені понаднормові
report-balance-title = План і факт
report-overtime = Понаднормові
report-target-hours = План
report-actual-hours = Факт
report-running = Наростаючим підсумком
report-by-day = За днем
report-by-details = Деталі місяця
report-col-time = Час
report-col-duration = Тривалість
report-col-note = Нотатка
report-no-entries = За цей місяць записів немає.
report-details-totals = Підсумки місяця
report-date = Дата
report-difference = Різниця
overview-running = Накопичені понаднормові
report-balance-note = План: робочі дні до сьогодні × робочі години на день. Святкові дні не є робочими. Факт: робота над проєктами плюс оплачувана відсутність. Наростаючим підсумком: перенесення плюс понаднормові до кінця кожного періоду.
nav-holidays = Свята
holidays-title = Свята
holidays-note = Дні без робочого часу. Їх не враховують у планах і в жодному зі звітів.
holidays-empty = У цьому році свят немає.
holidays-date = Дата
holidays-add = Додати свято
holidays-import-title = Імпорт із календаря
holidays-import-hint = Адреса файлу iCalendar (.ics). Його події на весь день додаються як свята; дні, які вже є в списку, зберігають свою назву.
holidays-url = Адреса календаря
holidays-import = Імпортувати
holidays-import-done = Додано: { $added }, уже в списку: { $existing }.
holidays-import-failed = Не вдалося імпортувати
holidays-invalid-date = Введіть дійсну дату.
holiday-label = Свято
holidays-paste-title = Вставити файл календаря
holidays-paste-hint = Відкрийте файл .ics у текстовому редакторі та вставте сюди весь його вміст.
holidays-paste-button = Імпортувати вставлений файл
nav-tokens = Токени
tokens-title = Токени командного рядка
tokens-note = Токени дають змогу клієнту t-rex у командному рядку входити в систему. Якщо відкликати токен, комп’ютер, який його використовує, вийде із системи.
tokens-empty = Токенів поки немає. Виконайте `t-rex login`, щоб створити токен.
tokens-created = Створено
tokens-revoke = Відкликати
tokens-revoke-confirm = Відкликати цей токен? Комп’ютер, який його використовує, вийде із системи.
tokens-expires = Спливає
tokens-expired = Сплив

### Footer
footer-project = Проєкт на GitHub
footer-commit = коміт { $hash }
footer-version = версія { $version }

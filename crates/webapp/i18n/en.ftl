### Title
title = Time Recordings

### Navigation
nav-calendar = Calendar
nav-projects = Projects
nav-absences = Absences
nav-settings = Settings

### Common
loading = Loading…
loading-failed = Could not load data
save-failed = Could not save
delete-failed = Could not delete
save = Save
add = Add
edit = Edit
delete = Delete
cancel = Cancel
name = Name
color = Color
archived = Archived
paid = Paid

### Projects
projects-title = Projects
no-projects = No projects yet.

### Absences
absences-title = Absence kinds
no-absences = No absence kinds yet.

### Settings
settings-title = Settings
theme-label = Theme
theme-system = System
language-system = System
language-label = Language
daily-hours-label = Working hours per day
invalid-hours = Enter a number of hours between 0 and 24.
settings-saved = Settings saved

### week days
Monday = Mo
Tuesday = Tu
Wednesday = We
Thursday = Th
Friday = Fr
Saturday = Sa
Sunday = Su

### Months
January = January
February = February
March = March
April = April
May = May
June = June
July = July
August = August
September = September
October = October
November = November
December = December

###
jump-to-current-day = Jump to current day

### Time recording and overview
record-title = Time recording
record-start = Start
record-end = End
record-duration = Duration
unit-minutes = Minutes
unit-hours = Hours
record-target = Project or absence
record-choose = Choose…
record-added = Time record added
records-of-day = Records of this day
no-records = No time records on this day.
has-records = Has time records
overview-title = Overview
overview-day = Day
overview-month = Month
overview-projects = Projects
overview-absences = Absences
err-start-missing = Enter a start time.
err-start-invalid = The start time must look like 09:30.
err-end-invalid = The end time must look like 17:00.
err-duration-missing = Enter an end time or a duration.
err-duration-invalid = The duration must be a positive number.
err-end-before-start = The end must be after the start.
err-duration-mismatch = The end time and the duration do not match.
err-past-midnight = A time record must end on the same day.
err-overlap = This overlaps another time record on this day.
err-target-missing = Choose a project or an absence.
record-updated = Time record updated
settings-show-email = Show my email in the header (default: my name)
settings-break-label = Unpaid break per time record, in minutes (default 45)
record-break = Break
err-break-invalid = Break must be a number of minutes between 0 and 1440.

### Reports
nav-reports = Reports
report-title = Reports
report-by-project = By project
report-by-month = By month
report-by-year = By year
report-export-pdf = Export PDF
report-empty = No time records yet.
report-work = Work
report-absences = Absences
report-break = Break (unpaid)
report-total = Total
report-period = Month
report-line = Project / absence
err-break-too-long = The break is longer than the time from start to end.
record-now = Now
settings-carry-over-label = Overtime carried over, H:MM, may be negative (e.g. -1:30 or +12:00)
invalid-carry-over = Enter the overtime as H:MM, e.g. +12:30 or -1:45.
report-carry-over = Carry-over
report-work-period = Work in period
report-balance = Running overtime
report-balance-title = Target and actual
report-overtime = Overtime
report-target-hours = Target
report-actual-hours = Actual
report-running = Running
report-by-day = By day
report-by-details = Month detail
report-col-time = Time
report-col-duration = Duration
report-col-note = Note
report-no-entries = No bookings in this month.
report-details-totals = Month totals
report-date = Date
report-difference = Difference
overview-running = Running overtime
report-balance-note = Target: working days up to today × daily working hours. Holidays are not working days. Actual: project work plus paid absence. Running: carry-over plus the overtime up to the end of each period.
nav-holidays = Holidays
holidays-title = Holidays
holidays-note = Days without working time. They are left out of the targets and all reports.
holidays-empty = No holidays in this year.
holidays-date = Date
holidays-add = Add holiday
holidays-import-title = Import from a calendar
holidays-import-hint = Address of an iCalendar (.ics) file. Its all-day events are added as holidays; days already listed keep their name.
holidays-url = Calendar address
holidays-import = Import
holidays-import-done = Added: { $added }, already listed: { $existing }.
holidays-import-failed = Import failed
holidays-invalid-date = Enter a valid date.
holiday-label = Holiday
holidays-paste-title = Paste calendar file
holidays-paste-hint = Open the .ics file in a text editor and paste its whole content here.
holidays-paste-button = Import pasted file
nav-tokens = Tokens
tokens-title = Command line tokens
tokens-note = Tokens let the t-rex command line client sign in. Revoking a token signs out the computer that uses it.
tokens-empty = No tokens yet. Run `t-rex login` to create one.
tokens-created = Created
tokens-revoke = Revoke
tokens-revoke-confirm = Revoke this token? The computer that uses it is signed out.
tokens-expires = Expires
tokens-expired = Expired

### Footer
footer-project = Project on GitHub
footer-commit = commit { $hash }
footer-version = version { $version }

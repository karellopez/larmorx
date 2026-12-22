# errno after the C library's first look at the time zone (glibc 2.35, black box)

Track A's relay 79 (2026-12-22). FreeSurfer's programs print the C library's `errno` in some error
messages ("error: No such file or directory"), so a library call that leaves `errno` set changes
their output. The C library reads the process's time zone at the first `localtime`, `localtime_r`,
`gmtime`, `gmtime_r`, `ctime`, `mktime`, `strftime` with `%Z` or `tzset`; when the zone's file
cannot be read, that first call leaves `errno` set. These probes show it from the outside (no C
library source read).

    validation/investigations/glibc-zone-errno/run.sh <out folder>

Observed on Ubuntu 22.04 (glibc 2.35), 2026-12-22 (`/etc/localtime` a link to a zone file):

- The zone's file: `TZ` unset, `/etc/localtime`; `TZ` empty or `:`, none (UTC); otherwise, after
  one leading `:`, an absolute path or a name under `TZDIR` (else `/usr/share/zoneinfo`).
- When that file cannot be read, `errno` becomes the reason: ENOENT (2) for `UTC0`, `:UTC0`,
  `GMT+1`, `<+0530>-5:30`, `garbage1x`, `/nonexistent`, `::UTC` (the name `:UTC`); EISDIR (21) for
  a folder (`America`); EACCES (13) for a file that cannot be opened; ENAMETOOLONG (36) for a
  300-byte name. A file that can be read leaves `errno` alone, whether it holds a zone or not
  (`/etc/passwd`, an empty file): `errno` 5 before stays 5.
- Only the first such call of the process sets it; later ones leave `errno` alone while `TZ` stays
  the same (a new `TZ` value is looked up again at the next `localtime`).
- `asctime`, `time` and `strftime("%c")` without `%Z` do not look at the zone.

larmorx's FreeSurfer programs give these values at the first date they compute (a name Linux refuses
by its length, 4,096 bytes or more or a part over 255 bytes, gives ENAMETOOLONG on every platform:
Windows answers a long part otherwise); on Windows, with
`TZ` unset, none (no `/etc/localtime` there; the system's zone is always present, as that file is
on Linux).

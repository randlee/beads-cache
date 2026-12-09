# Generated application

`app/` is the sc-runtime `v0.5.0` application workspace (`bd-cache`, SQLite, cron).
The pin is [`PIN`](PIN).

The daemon opens one SQLite file. Cron startup creates `sc_cron_schedules` on
that handle. Scaffold process config is `sc_config::load` of `config/default.json`.
The CLI does not open the database and does not start the daemon.

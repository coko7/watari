#!/bin/sh
# Runs Watari as an unprivileged user. Starts as root only to take over /data,
# whose files belong to root in volumes created by images up to 1.1.0.
set -e
if [ "$(id -u)" = 0 ]; then
    chown -R watari:watari /data
    exec setpriv --reuid=watari --regid=watari --init-groups --no-new-privs watari "$@"
fi
exec watari "$@"

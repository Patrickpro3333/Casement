#!/bin/bash
# Runs as root in a clean container: prepares it ($1), makes a normal user with sudo, installs Casement as that
# user with install.sh --yes, then runs check.sh as the user. Started by tests/install-in-containers.sh.
set -e
bash -c "$1"
useradd -m -s /bin/bash tester && echo 'tester ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/tester
cp -r /src /home/tester/Casement && chown -R tester: /home/tester/Casement
set +e
su - tester -c "cd ~/Casement && bash install.sh --yes $2" > /tmp/install.log 2>&1; code=$?
echo "  installer exit code: $code"
grep -E '^   (skipped|needs|the Docklike|patched|installed)' /tmp/install.log | sed 's/^ */  info  /'
[ $code = 0 ] || { tail -30 /tmp/install.log; exit 1; }
su - tester -c 'bash ~/Casement/tests/container/check.sh'
mode=xfce; [[ $2 == *--lxqt* ]] && { mode=lxqt; su - tester -c 'bash ~/Casement/tests/container/lxqt-check.sh'; }
timeout 300 su - tester -c "dbus-run-session -- bash ~/Casement/tests/container/visual.sh $mode $3"
cp /tmp/$3*.png /tmp/$3.webm /tmp/$3-windows.txt /out/ 2>/dev/null; chmod a+r /out/* 2>/dev/null
exit 0

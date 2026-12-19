#!/bin/sh
# sudo sh install.sh        smooth boot splash and Welcome spinner
# sudo sh install.sh undo   back to how it was
set -e
H=$(dirname "$(readlink -f "$0")")/..
P=/etc/plymouth/plymouthd.conf
if [ "$1" = undo ]; then
    rm -f /etc/xdg/lightdm/lightdm.conf.d/60-session-cover.conf /usr/local/lib/win11/greeter-setup /etc/mkinitcpio.conf.d/20-i915-early.conf
    [ -f $P.before-i915 ] && cp $P.before-i915 $P
    install -m644 "$H/lightdm-theme/win11/greeter.js.before-spinner-sync" /usr/share/lightdm-webkit/themes/win11/greeter.js
else
    install -D -m755 "$H/rust/target/release/session-cover" /usr/local/bin/session-cover   # built by install.sh
    install -D -m755 "$H/rust/target/release/greeter-setup" /usr/local/lib/win11/greeter-setup
    install -D -m644 "$H/smooth-boot/lightdm-session-cover.conf" /etc/xdg/lightdm/lightdm.conf.d/60-session-cover.conf
    install -m644 "$H/lightdm-theme/win11/greeter.js" /usr/share/lightdm-webkit/themes/win11/greeter.js
    install -D -m644 "$H/smooth-boot/mkinitcpio-i915-early.conf" /etc/mkinitcpio.conf.d/20-i915-early.conf
    [ -f $P.before-i915 ] || cp $P $P.before-i915
    sed -i 's/^UseSimpledrm=1/UseSimpledrm=0/' $P   # the splash waits for the Intel driver (now there at once)
fi
echo "== rebuilding the boot images"; limine-mkinitcpio 2>&1 | tail -4
echo "== check"; grep UseSimpledrm $P; lightdm --show-config 2>&1 | grep greeter-setup || echo "greeter-setup: none"
for f in $(find /boot -path '*linux-cachyos*' -name 'initramfs*' ! -name '*fallback*'); do echo "$f: $(stat -c %s "$f" | numfmt --to=iec), i915 inside: $(lsinitcpio "$f" | grep -c 'i915\.ko'), splash setting: $(t=$(mktemp -d); cd $t && lsinitcpio --cpio -x "$f" >/dev/null 2>&1; grep -o 'UseSimpledrm=.' etc/plymouth/plymouthd.conf; rm -rf $t)"; done

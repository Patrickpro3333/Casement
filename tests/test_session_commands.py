# Tests for running inside LXQt (session_command in win11-quick-settings): leave and power-settings commands.
# Run: python3 -I tests/test_session_commands.py
import importlib.machinery, importlib.util, os, sys
loader = importlib.machinery.SourceFileLoader("qs", os.path.join(os.path.dirname(os.path.realpath(__file__)), "..", "bin", "win11-quick-settings"))
qs = importlib.util.module_from_spec(importlib.util.spec_from_loader("qs", loader)); loader.exec_module(qs)
ok = True
def check(what, got, want):
    global ok
    good = tuple(got) == tuple(want); ok &= good
    print(f"{'ok  ' if good else 'FAIL'} {what}: {tuple(got)!r}" + ("" if good else f" (want {tuple(want)!r})"))
qs.LXQT = False
check("XFCE: sign out unchanged", qs.session_command(("xfce4-session-logout", "--logout", "--fast")), ("xfce4-session-logout", "--logout", "--fast"))
check("XFCE: power settings unchanged", qs.session_command(("xfce4-power-manager-settings",)), ("xfce4-power-manager-settings",))
qs.LXQT = True
for flag, want in (("--logout", "--logout"), ("--suspend", "--suspend"), ("--halt", "--shutdown"), ("--reboot", "--reboot")):
    check(f"LXQt: {flag}", qs.session_command(("xfce4-session-logout", flag, "--fast")), ("lxqt-leave", want))
check("LXQt: power settings", qs.session_command(("xfce4-power-manager-settings",)), ("lxqt-config-powermanagement",))
check("LXQt: other commands unchanged", qs.session_command(("thunar",)), ("thunar",))
sys.exit(0 if ok else 1)

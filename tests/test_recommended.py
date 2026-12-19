# Tests for the Start menu's Recommended (most-opened apps) in win11-quick-settings, without starting the app.
# Run: python3 -I ~/.local/share/xfce-win11/start-menu-tests/test_recommended.py
import importlib.machinery, importlib.util, json, os, sys, tempfile
path = os.path.join(os.path.dirname(os.path.realpath(__file__)), "..", "bin", "win11-quick-settings")
loader = importlib.machinery.SourceFileLoader("qs", path)
qs = importlib.util.module_from_spec(importlib.util.spec_from_loader("qs", loader)); loader.exec_module(qs)
tmp = tempfile.mkdtemp(); qs.USAGE_FILE = os.path.join(tmp, "app-usage.json")
ok = True
def check(what, got, want):
    global ok
    good = got == want; ok &= good
    print(f"{'ok  ' if good else 'FAIL'} {what}: {got!r}" + ("" if good else f" (want {want!r})"))

# the app a launch scope names
if qs.app_info("com.anthropic.Claude.desktop"):   # apps this machine happens to have
    check("Claude scope", qs.scope_app("app-com.anthropic.Claude-2836.scope"), "com.anthropic.Claude.desktop")
brave = "com.brave.Browser.desktop" if qs.app_info("com.brave.Browser.desktop") else None
check("flatpak scope", qs.scope_app("app-flatpak-com.brave.Browser-1234.scope"), brave)
check("escaped dash", qs.scope_app("app-xfce4\\x2dterminal-77.scope"), "xfce4-terminal.desktop")
check("no such app", qs.scope_app("app-steam-app322170-5.scope"), None)
check("login session", qs.scope_app("session-2.scope"), None)

# the app a window belongs to, by its class (pid 1's cgroup is not an app scope)
class Win:
    def __init__(self, group, inst, pid=1): self.g, self.i, self.p = group, inst, pid
    def get_class_group_name(self): return self.g
    def get_class_instance_name(self): return self.i
    def get_pid(self): return self.p
if qs.app_info("firefox.desktop"):
    check("Firefox window", qs.window_app(Win("firefox", "Navigator")), "firefox.desktop")
check("Thunar window", qs.window_app(Win("Thunar", "thunar")), "thunar.desktop")
check("terminal window", qs.window_app(Win("Xfce4-terminal", "xfce4-terminal")), "xfce4-terminal.desktop")
if qs.app_info("com.anthropic.Claude.desktop"):
    check("Claude window", qs.window_app(Win("com.anthropic.Claude", "com.anthropic.claude")), "com.anthropic.Claude.desktop")
check("unknown window", qs.window_app(Win("NoSuchThing", "nosuchthing")), None)
# by scope only for the process the scope was started for, not for what it started (like this test, run from Claude)
scope = open("/proc/self/cgroup").read().strip().rsplit("/", 1)[-1]
main = int(scope.rsplit("-", 1)[1].split(".")[0]) if scope.startswith("app-") else None
if main:
    check("window of a scope's main process", qs.window_app(Win("Unknown", "unknown", main)), qs.scope_app(scope))
    check("window of a process it started", qs.window_app(Win("Unknown", "unknown", os.getpid())), None)

# first use: counts start from the journal, and are saved
usage = qs.load_usage()
check("first use saves the counts (from the journal, if it has any)", isinstance(usage, dict) and os.path.exists(qs.USAGE_FILE), True)
print("     from the journal:", sorted(((e["n"], d) for d, e in usage.items()), reverse=True)[:6])

# ranking: most opened first, ties by the latest, uninstalled apps left out
a, b, c = [x.get_id() for x in qs.Gio.AppInfo.get_all() if x.should_show() and x.get_id()][:3]   # any 3 installed apps
qs.save_usage({c: {"n": 3, "last": 10}, a: {"n": 5, "last": 1}, b: {"n": 3, "last": 20}, "gone.desktop": {"n": 99, "last": 5}})
ranked = [i.get_id() for i, _ in qs.QuickSettings.sm_used_apps(None, 10)]
check("ranking: most opened first, ties by the latest, uninstalled left out", ranked, [a, b, c])
check("limit", len(qs.QuickSettings.sm_used_apps(None, 2)), 2)
os.remove(qs.USAGE_FILE); os.rmdir(tmp)
sys.exit(0 if ok else 1)

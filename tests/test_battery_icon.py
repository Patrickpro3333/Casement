# Tests for the iOS-style battery (draw_battery) and hiding it from the taskbar (write_power_button) in win11-quick-settings.
# Run: python3 -I ~/.local/share/xfce-win11/start-menu-tests/test_battery_icon.py
import importlib.machinery, importlib.util, os, re, sys, tempfile
import cairo
loader = importlib.machinery.SourceFileLoader("qs", os.path.join(os.path.dirname(os.path.realpath(__file__)), "..", "bin", "win11-quick-settings"))
qs = importlib.util.module_from_spec(importlib.util.spec_from_loader("qs", loader)); loader.exec_module(qs)
tmp = tempfile.mkdtemp(); qs.POWER_DIR = tmp; qs.TASKBAR_PREFS = os.path.join(tmp, "taskbar.json")
ok = True
def check(what, got, want):
    global ok
    good = got == want; ok &= good
    print(f"{'ok  ' if good else 'FAIL'} {what}: {got!r}" + ("" if good else f" (want {want!r})"))

# the digits are cut out: inside the body, some pixels are fully transparent (the background shows through)
def battery_pixels(pct, state):
    img = cairo.ImageSurface(cairo.FORMAT_ARGB32, 40, 17); cr = cairo.Context(img)
    qs.draw_battery(cr, 0, 0, 36, 17, pct, state); img.flush()
    d, st = img.get_data(), img.get_stride()
    return [d[y * st + x * 4 + 3] for y in range(5, 12) for x in range(8, 26)]   # alpha, middle of the body
for pct, state in ((100, 4), (57, 2), (12, 2)):
    a = battery_pixels(pct, state)
    check(f"{pct}%: digits cut out, body solid around them", (min(a) == 0, max(a) == 255 if pct > 50 else max(a) > 100), (True, True))
img = cairo.ImageSurface(cairo.FORMAT_ARGB32, 60, 30); qs.draw_battery(cairo.Context(img), 4, 8, 36, 17, 50, 1)
img.flush(); d = img.get_data(); st = img.get_stride()
check("charging: bolt drawn above the top right corner", any(d[y * st + x * 4 + 3] for y in range(1, 8) for x in range(28, 42)), True)

# the taskbar button: battery + sun, or the sun alone once hidden; never empty
size = lambda: cairo.ImageSurface.create_from_png(os.path.join(tmp, "button.png")).get_width()
tip = lambda: re.search(r"<tool>(.*)</tool>", open(os.path.join(tmp, "genmon.xml")).read(), re.S).group(1)
check("shown by default", qs.battery_on_taskbar(), True)
qs.write_power_button((80, 2, "On battery"), 70); check("battery and sun", size(), 68)
qs.set_battery_on_taskbar(False); check("switched off", qs.battery_on_taskbar(), False)
qs.write_power_button((80, 2, "On battery"), 70); check("sun only", size(), 28)
check("tooltip still has the battery", tip().startswith("Battery: 80%"), True)
qs.write_power_button((80, 2, "On battery"), None); check("no sun: the battery stays", size(), 44)
qs.set_battery_on_taskbar(True); qs.write_power_button((80, 2, "On battery"), 70); check("switched back on", size(), 68)
for f in os.listdir(tmp): os.remove(os.path.join(tmp, f))
os.rmdir(tmp); sys.exit(0 if ok else 1)

# Tests for the battery panel's time left (battery_info, typical_rate, note_rate) in win11-quick-settings.
# Run: python3 -I ~/.local/share/xfce-win11/start-menu-tests/test_battery_time.py
import importlib.machinery, importlib.util, os, sys, tempfile
loader = importlib.machinery.SourceFileLoader("qs", os.path.join(os.path.dirname(os.path.realpath(__file__)), "..", "bin", "win11-quick-settings"))
qs = importlib.util.module_from_spec(importlib.util.spec_from_loader("qs", loader)); loader.exec_module(qs)
from gi.repository import GLib
tmp = tempfile.mkdtemp(); qs.BATTERY_RATE = os.path.join(tmp, "battery-rate.json")
ok = True
def check(what, got, want):
    global ok
    good = got == want; ok &= good
    print(f"{'ok  ' if good else 'FAIL'} {what}: {got!r}" + ("" if good else f" (want {want!r})"))

class Dev:  # UPower's DisplayDevice, as cached properties
    def __init__(self, **p): self.p = p
    def get_cached_property(self, name):
        v = self.p.get(name)
        return None if v is None else GLib.Variant("d" if isinstance(v, float) else "x" if name.startswith("Time") else "u", v)
status = lambda **p: qs.battery_info(Dev(**p))[2]

check("on battery, UPower's estimate", status(Percentage=60.0, State=2, TimeToEmpty=11400, Energy=22.0, EnergyRate=7.0), "On battery · lasts about 3 h 10 min")
check("on battery, no estimate yet: from the drain now", status(Percentage=60.0, State=2, TimeToEmpty=0, Energy=22.0, EnergyRate=11.0), "On battery · lasts about 2 h")
check("on battery, nothing known yet", status(Percentage=60.0, State=2, TimeToEmpty=0, Energy=22.0, EnergyRate=0.0), "On battery · working out how long it lasts")
check("plugged in, full, no history", status(Percentage=100.0, State=4, Energy=37.9, EnergyRate=0.0), "Fully charged · Plugged in")
check("charging", status(Percentage=50.0, State=1, TimeToFull=2400, Energy=19.0), "Charging · 40 min until full")

qs.note_rate(0.0); check("a zero reading is ignored", qs.typical_rate(), None)
qs.note_rate(10.0); check("first reading", qs.typical_rate(), 10.0)
qs.note_rate(30.0); check("next reading moves it by 1/20", qs.typical_rate(), 11.0)
check("plugged in, full, with history", status(Percentage=100.0, State=4, Energy=33.0, EnergyRate=0.0), "Fully charged · lasts about 3 h")
check("plugged in, not charging", status(Percentage=80.0, State=5, Energy=22.0, EnergyRate=0.0), "Plugged in, not charging · lasts about 2 h")
check("on battery, no estimate, no drain yet: from history", status(Percentage=60.0, State=2, TimeToEmpty=0, Energy=22.0, EnergyRate=0.0), "On battery · lasts about 2 h")
os.remove(qs.BATTERY_RATE); os.rmdir(tmp)
sys.exit(0 if ok else 1)

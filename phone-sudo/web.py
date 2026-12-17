#!/usr/bin/env python3
"""Sudo for Claude, in the phone's browser: shows the shared sudo prompt (tmux session "sudo" on the
"phone-sudo" socket, started by ~/.local/bin/phone-sudo) and types what you send into it.
Listens on 127.0.0.1 only; `tailscale serve` publishes it on the Tailscale network, and only the
phones listed in ~/.config/phone-sudo/phones (their Tailscale addresses) may use it. Nothing typed is
logged or stored."""
import http.server, ipaddress, json, os, socket, subprocess, sys, threading, time

PHONES_FILE = os.path.expanduser("~/.config/phone-sudo/phones")


def phones():
    """The phones allowed in: one Tailscale address per line of PHONES_FILE, "#" starts a comment.
    No file means no phones, so every request is refused."""
    found = set()
    try:
        with open(PHONES_FILE) as f:
            lines = [line.split("#", 1)[0].strip() for line in f]
    except OSError:
        return found
    for line in filter(None, lines):
        try:
            found.add(ipaddress.ip_address(line))
        except ValueError:
            print(f"not an address in {PHONES_FILE}: {line!r}", file=sys.stderr, flush=True)
    return found


PHONES = phones()
TMUX = ["tmux", "-L", "phone-sudo"]
PAGE = r"""<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<meta name="theme-color" content="#1c1c1c"><meta name="color-scheme" content="dark"><meta name="format-detection" content="telephone=no">
<meta name="apple-mobile-web-app-capable" content="yes"><meta name="mobile-web-app-capable" content="yes">
<meta name="apple-mobile-web-app-status-bar-style" content="black"><meta name="apple-mobile-web-app-title" content="Sudo">
<title>Sudo for Claude</title><style>
*{box-sizing:border-box}
html{-webkit-text-size-adjust:100%;text-size-adjust:100%;background:#1c1c1c}
body{margin:0;min-height:100vh;min-height:100dvh;color:#fff;font:1.125rem/1.45 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;
  -webkit-tap-highlight-color:transparent;padding:16px;
  padding:max(16px,env(safe-area-inset-top)) max(16px,env(safe-area-inset-right)) max(24px,env(safe-area-inset-bottom)) max(16px,env(safe-area-inset-left))}
main{max-width:30rem;margin:0 auto}
p{margin:0}
.top{margin-bottom:1rem;font-size:.875rem;color:#aaa}
#icon{margin-bottom:.75rem}
#icon svg{display:block;width:3.5rem;height:3.5rem}
svg.spin{animation:spin 1s linear infinite}
@keyframes spin{to{transform:rotate(360deg)}}
h1{margin:0 0 .5rem;font-size:1.625rem;line-height:1.25}
#text{margin-bottom:1.25rem;color:#e6e6e6}
#what{display:none;margin-bottom:1.25rem;padding:.875rem 1rem;border-radius:12px;background:#2b2b2b;overflow-wrap:break-word;word-wrap:break-word}
#what b,details b{display:block;margin-bottom:.25rem;font-size:.875rem;color:#aaa}
.what #what{display:block}
form{display:none}
.ask #pwbox,.wrong #pwbox,.open #replybox{display:block}
label{display:block;margin-bottom:.5rem;font-weight:600}
.row{display:flex}
input:not([type=checkbox]){flex:1;width:100%;min-width:0;min-height:3.5rem;padding:.5rem 1rem;border:2px solid #777;border-radius:12px;outline:none;
  background:#2b2b2b;color:#fff;font:inherit;font-size:1.25rem;-webkit-appearance:none;appearance:none}
input:not([type=checkbox]):focus{border-color:#4cc2ff}
.check{display:flex;align-items:center;min-height:2.75rem;margin:.5rem 0 0;font-weight:400;color:#ddd}
.check input{flex:none;width:1.5rem;height:1.5rem;margin:0 .75rem 0 0;accent-color:#4cc2ff}
button{min-height:3.5rem;padding:.5rem 1rem;border:0;border-radius:12px;color:#fff;font:inherit;font-weight:600;
  touch-action:manipulation;cursor:pointer;-webkit-appearance:none;appearance:none}
.row button{flex:none;min-width:5.5rem;margin-left:.5rem;background:#0067c0}
.row button:active{background:#005a9e}
#send:disabled{background:#3a3a3a;color:#aaa}
.note{margin-top:.75rem;font-size:.9375rem;color:#aaa}
details{margin-top:2rem;border-top:1px solid #333}
summary{padding:1rem 0;color:#aaa;cursor:pointer}
code,pre{display:block;margin:0 0 1rem;padding:.75rem;border-radius:8px;background:#000;color:#ddd;
  font:.8125rem/1.4 ui-monospace,Menlo,Consolas,monospace;white-space:pre-wrap;word-wrap:break-word;overflow-wrap:break-word}
pre{max-height:50vh;overflow:auto}
.ask #icon,.wrong #icon{animation:pulse 1.6s ease-in-out infinite}
@keyframes pulse{50%{transform:scale(1.1)}}
@media (prefers-reduced-motion:reduce){#icon,#icon svg{animation:none!important}}
@media (max-height:740px){#icon{margin-bottom:.5rem}#icon svg{width:2.75rem;height:2.75rem}h1{font-size:1.375rem}#text,#what{margin-bottom:1rem}}
@media (max-height:500px){#icon{display:none}.top{margin-bottom:.5rem}}
</style></head><body class="connecting"><main>
<p class="top">Sudo for Claude &middot; your laptop</p>
<div id="icon" aria-hidden="true"></div>
<div aria-live="polite"><h1 id="title">Connecting…</h1><p id="text">One moment.</p></div>
<div id="what"><b>Claude wants to:</b><span id="reason"></span></div>
<form id="pwbox" autocomplete="off">
  <label for="pw">Your laptop password</label>
  <div class="row"><input id="pw" type="password" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false"
    enterkeyhint="send" placeholder="Type it here"><button id="send" disabled>Send</button></div>
  <label class="check"><input type="checkbox" id="eye"> Show what I type</label>
  <p class="note">This is the password you use to unlock your laptop. It goes straight to your laptop and is not saved anywhere.</p>
</form>
<details><summary>Technical details</summary>
  <b>Command</b><code id="cmd">(none)</code>
  <b>What the laptop shows</b><pre id="scr">(nothing)</pre>
  <form id="replybox" autocomplete="off">
    <label for="reply">If the text above asks you a question, type your answer:</label>
    <div class="row"><input id="reply" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" enterkeyhint="send"><button>Send</button></div>
  </form>
</details>
</main><script>
const $ = (id) => document.getElementById(id);
const C = {blue: "#4cc2ff", green: "#6ccb5f", red: "#ff99a4", amber: "#fce100", gray: "#9a9a9a"};
function svg(color, glyph, cls) {  // a glyph on a tinted disc, drawn in a 48 x 48 box
  return '<svg viewBox="0 0 48 48"' + (cls ? ' class="' + cls + '"' : "") + ' fill="none" stroke="' + color +
    '" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><circle cx="24" cy="24" r="24" fill="' + color +
    '" fill-opacity=".16" stroke="none"/>' + glyph + "</svg>";
}
const ICONS = {
  key: svg(C.blue, '<circle cx="17" cy="24" r="6"/><path d="M23 24h13m-5 0v5m4-5v4"/>'),
  busy: svg(C.blue, '<circle cx="24" cy="24" r="11" stroke-opacity=".25"/><path d="M24 13a11 11 0 0 1 11 11"/>', "spin"),
  check: svg(C.green, '<path d="M15 24.5l6 6 12-13"/>'),
  cross: svg(C.red, '<path d="M17 17l14 14m0-14L17 31"/>'),
  alert: svg(C.amber, '<path d="M24 14v12"/><circle cx="24" cy="33" r="1.5" fill="' + C.amber + '"/>'),
  offline: svg(C.gray, '<path d="M13 21.5a16 16 0 0 1 22 0M17.5 26.5a9.5 9.5 0 0 1 13 0"/><circle cx="24" cy="32" r="1.5" fill="' + C.gray + '"/><path d="M14 14l20 20"/>'),
  blocked: svg(C.red, '<circle cx="24" cy="24" r="11"/><path d="M16.5 31.5l15-15"/>'),
  sleep: svg(C.gray, '<path d="M27 14.5a10 10 0 1 0 6.5 13.5a8 8 0 0 1-6.5-13.5z"/>'),
};
const S = {  // icon, title, text for each moment
  connecting: ["busy", "Connecting…", "One moment."],
  off: ["offline", "Can't reach your laptop", "Check that Tailscale is turned on on this phone, and that your laptop is switched on. This page keeps trying by itself."],
  denied: ["blocked", "This phone isn't allowed", "For safety, only your own phones can use this page. Ask Claude to add this phone."],
  idle: ["sleep", "Nothing to do right now", "When Claude needs your password, it shows up here by itself. You can leave this page open."],
  ask: ["key", "Your laptop needs your password", "Claude needs your OK to change something on your laptop. Type your password below, then tap Send."],
  wrong: ["cross", "Wrong password", "That password didn't work. Type it again carefully. Tip: tick Show what I type to check it."],
  sending: ["busy", "Sending…", "One moment."],
  running: ["busy", "Working on it…", "Please wait. You don't need to do anything."],
  done: ["check", "All done!", "It worked. You don't need to do anything else."],
  locked: ["alert", "It didn't work", "The password was wrong too many times, so nothing was changed. Ask Claude to try again."],
  failed: ["alert", "It didn't work", "Something went wrong. Claude can see what happened, so you don't need to do anything."],
};
let prompt = false, busy = false, sending = false, last = "";
function put(id, text) { const e = $(id); if (e.textContent !== text) e.textContent = text; }  // unchanged text is not re-announced
function canSend() { $("send").disabled = sending || !$("pw").value; }
function set(name, extra) {
  const icon = $("icon");
  if (icon.getAttribute("data-k") !== S[name][0]) { icon.innerHTML = ICONS[S[name][0]]; icon.setAttribute("data-k", S[name][0]); }
  put("title", S[name][1]); put("text", S[name][2]);
  document.body.className = name + (extra || "");
  document.title = name === "ask" || name === "wrong" ? "Password needed - Sudo for Claude" : "Sudo for Claude";
  canSend();
}
function show(on) { $("pw").type = on ? "text" : "password"; $("eye").checked = on; }
async function poll() {
  if (busy || sending) return;
  busy = true;
  const ctl = window.AbortController ? new AbortController() : null, timer = ctl && setTimeout(() => ctl.abort(), 6000);
  try {
    const r = await fetch("/screen", {cache: "no-store", signal: ctl ? ctl.signal : undefined});
    if (r.status === 403) return set("denied");
    const j = await r.json(), text = j.text || "";
    const lines = text.split("\n").filter((l) => l.trim()), end = lines[lines.length - 1] || "";
    const fin = /Finished \(exit (\d+)\)/.exec(end), open = j.waiting && !fin, was = prompt;
    prompt = open && /(password|passphrase)[^:]*:\s*$/i.test(end);
    if (fin) last = fin[1] === "0" ? "done" : /incorrect password attempt/.test(text) ? "locked" : "failed";
    if (prompt) last = "";
    put("reason", j.reason || ""); put("cmd", j.command || "(none)"); put("scr", text || "(nothing)");
    $("scr").scrollTop = $("scr").scrollHeight;
    const wrong = prompt && /Sorry, try again/.test(lines[lines.length - 2] || "");
    set(wrong ? "wrong" : prompt ? "ask" : open ? "running" : last || "idle", (open ? " open" : "") + (j.reason && (open || fin) ? " what" : ""));
    if (prompt && !was) { $("pw").focus(); if (navigator.vibrate && (!navigator.userActivation || navigator.userActivation.hasBeenActive)) navigator.vibrate(150); }
  } catch (e) {
    set("off");
  } finally {
    if (timer) clearTimeout(timer);
    busy = false;
  }
}
async function type(value) {
  sending = true;
  let ok = false;
  try { ok = (await fetch("/type", {method: "POST", headers: {"X-Sudo-Page": "1"}, body: value})).ok; } catch (e) {}
  sending = false;
  if (!ok) alert("That didn't get through. Check your internet connection and try again.");
  poll();
}
$("pwbox").onsubmit = (e) => {
  e.preventDefault();
  const v = $("pw").value;
  if (!v || sending) return;
  $("pw").value = ""; show(false); prompt = false;
  set("sending", $("reason").textContent ? " what" : "");
  type(v);
};
$("replybox").onsubmit = (e) => { e.preventDefault(); const v = $("reply").value; $("reply").value = ""; if (!sending) type(v); };
["pointerdown", "mousedown"].forEach((t) => $("eye").parentNode.addEventListener(t, (e) => e.preventDefault()));  // keeps the keyboard open
$("eye").onchange = () => { show($("eye").checked); $("pw").focus(); };
$("pw").oninput = canSend;
document.addEventListener("visibilitychange", () => { if (!document.hidden) poll(); });
set("connecting");
poll();
setInterval(poll, 1000);
</script></body></html>""".encode()


def screen():
    r = subprocess.run(TMUX + ["capture-pane", "-p", "-t", "sudo"], capture_output=True, text=True)
    return r.stdout.rstrip() if r.returncode == 0 else None


def option(name):  # set on the session by phone-sudo: what the command does in plain words, and the command
    return subprocess.run(TMUX + ["show-options", "-t", "sudo", "-v", "-q", name], capture_output=True, text=True).stdout.strip()


class Handler(http.server.BaseHTTPRequestHandler):
    last = time.monotonic()  # the latest request, for the idle exit

    def allowed(self):
        Handler.last = time.monotonic()
        # tailscale serve appends the caller's Tailscale address; only local processes reach 127.0.0.1 otherwise
        caller = self.headers.get("X-Forwarded-For", "").split(",")[-1].strip()
        try:
            if ipaddress.ip_address(caller) in PHONES:
                return True
        except ValueError:
            pass
        print("refused a request from", caller or "(no address)", file=sys.stderr, flush=True)
        self.send_error(403)
        return False

    def reply(self, body, ctype):
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if not self.allowed():
            return
        if self.path == "/":
            self.reply(PAGE, "text/html; charset=utf-8")
        elif self.path == "/screen":
            s = screen()
            info = {"waiting": s is not None, "text": s or ""}
            if s is not None:
                info.update(reason=option("@reason"), command=option("@command"))
            self.reply(json.dumps(info).encode(), "application/json")
        else:
            self.send_error(404)

    def do_POST(self):
        if not self.allowed():
            return
        # other sites open in the phone's browser cannot send this header to us (the browser asks first, we never agree)
        if self.path != "/type" or self.headers.get("X-Sudo-Page") != "1":
            return self.send_error(403)
        n = int(self.headers.get("Content-Length") or 0)
        if n > 1024:
            return self.send_error(413)
        text = self.rfile.read(n)
        if screen() is None:
            return self.send_error(409)
        # through a tmux buffer on stdin, so the password never shows in a command line (ps); -d deletes the buffer
        ok = (subprocess.run(TMUX + ["load-buffer", "-b", "pw", "-"], input=text).returncode == 0
              and subprocess.run(TMUX + ["paste-buffer", "-d", "-b", "pw", "-t", "sudo"]).returncode == 0
              and subprocess.run(TMUX + ["send-keys", "-t", "sudo", "Enter"]).returncode == 0)
        self.reply(b"ok" if ok else b"failed", "text/plain")

    def log_message(self, fmt, *args):
        pass  # no request log at all


if __name__ == "__main__":
    if os.environ.get("LISTEN_FDS") == "1":  # started by phone-sudo-web.socket when the page is opened
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 7682), Handler, bind_and_activate=False)
        srv.socket = socket.socket(fileno=3)

        def idle_exit():  # give the memory back after 5 minutes without visits; the socket starts it again
            while not time.sleep(30) and time.monotonic() - Handler.last < 300:
                pass
            srv.shutdown()
        threading.Thread(target=idle_exit, daemon=True).start()
    else:
        srv = http.server.ThreadingHTTPServer(("127.0.0.1", 7682), Handler)
    srv.serve_forever()

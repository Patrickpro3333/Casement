//! Sudo for Claude, in the phone's browser: shows the shared sudo prompt (tmux session "sudo" on the "phone-sudo"
//! socket, started by ~/.local/bin/phone-sudo) and types what you send into it.
//! Listens on 127.0.0.1 only; `tailscale serve` publishes it on the Tailscale network, and only the phones listed in
//! ~/.config/phone-sudo/phones (their Tailscale addresses) may use it. Nothing typed is logged or stored.
use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::os::fd::FromRawFd;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TMUX: [&str; 3] = ["tmux", "-L", "phone-sudo"];
static LAST: AtomicU64 = AtomicU64::new(0); // seconds: the latest request, for the idle exit

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// The phones allowed in: one Tailscale address per line, "#" starts a comment. No file means no phones.
fn phones(text: &str, file: &str) -> Vec<IpAddr> {
    text.lines().map(|l| l.split('#').next().unwrap().trim()).filter(|l| !l.is_empty()).filter_map(|l| {
        l.parse().map_err(|_| eprintln!("not an address in {file}: {l:?}")).ok()
    }).collect()
}

fn tmux(args: &[&str]) -> Command { let mut c = Command::new(TMUX[0]); c.args(&TMUX[1..]).args(args); c }

fn screen() -> Option<String> {
    let o = tmux(&["capture-pane", "-p", "-t", "sudo"]).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
}

/// Set on the session by phone-sudo: what the command does in plain words, and the command.
fn option(name: &str) -> String {
    tmux(&["show-options", "-t", "sudo", "-v", "-q", name]).stderr(Stdio::null()).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Types `text` into the prompt through a tmux buffer on stdin, so it never shows in a command line (ps).
fn type_in(text: &[u8]) -> bool {
    let load = tmux(&["load-buffer", "-b", "pw", "-"]).stdin(Stdio::piped()).spawn().and_then(|mut c| {
        c.stdin.take().unwrap().write_all(text)?;
        c.wait()
    });
    load.is_ok_and(|s| s.success())
        && tmux(&["paste-buffer", "-d", "-b", "pw", "-t", "sudo"]).status().is_ok_and(|s| s.success())
        && tmux(&["send-keys", "-t", "sudo", "Enter"]).status().is_ok_and(|s| s.success())
}

struct Request { method: String, path: String, headers: Vec<(String, String)>, body: Vec<u8> }

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

/// Reads one request; Err(status) for one that is too big or malformed.
fn read_request(r: &mut impl BufRead) -> Result<Request, u16> {
    let mut lines = Vec::new();
    let mut size = 0;
    loop {
        let mut l = String::new();
        if r.read_line(&mut l).map_err(|_| 400u16)? == 0 { return Err(400); }
        size += l.len();
        if size > 16384 { return Err(431); }
        let l = l.trim_end_matches(['\r', '\n']).to_string();
        if l.is_empty() { break; }
        lines.push(l);
    }
    let mut first = lines.first().ok_or(400u16)?.split(' ');
    let (method, path) = (first.next().unwrap_or("").to_string(), first.next().ok_or(400u16)?.to_string());
    let headers: Vec<_> = lines[1..].iter().filter_map(|l| {
        let (k, v) = l.split_once(':')?;
        Some((k.trim().to_string(), v.trim().to_string()))
    }).collect();
    let mut req = Request { method, path, headers, body: vec![] };
    let n: usize = req.header("Content-Length").map_or(Ok(0), str::parse).map_err(|_| 400u16)?;
    if n > 1024 { return Err(413); }
    req.body = vec![0; n];
    r.read_exact(&mut req.body).map_err(|_| 400u16)?;
    Ok(req)
}

/// Browsers always send Host. A page on another site whose name was re-pointed at 127.0.0.1 (DNS rebinding) counts as
/// "same origin" and could set X-Forwarded-For itself, so only the names this server is reached by are let in:
/// localhost, an address, or a tailnet name. A request with no Host (not a browser) is left to the address check.
fn host_ok(host: Option<&str>) -> bool {
    let Some(h) = host else { return true };
    let h = h.trim().to_ascii_lowercase();
    let name = if h.starts_with('[') { return true } else { h.rsplit_once(':').map_or(h.as_str(), |(n, _)| n) };
    let name = name.trim_end_matches('.');
    name == "localhost" || name.parse::<IpAddr>().is_ok() || name.ends_with(".ts.net")
}

/// The response's status, content type and body.
fn respond(req: &Request, allowed: &[IpAddr]) -> (u16, &'static str, Vec<u8>) {
    LAST.store(now(), Ordering::Relaxed);
    // tailscale serve appends the caller's Tailscale address; only local processes reach 127.0.0.1 otherwise
    let caller = req.header("X-Forwarded-For").unwrap_or("").rsplit(',').next().unwrap().trim();
    if !caller.parse::<IpAddr>().is_ok_and(|ip| allowed.contains(&ip)) {
        eprintln!("refused a request from {}", if caller.is_empty() { "(no address)" } else { caller });
        return (403, "text/plain", b"Forbidden".to_vec());
    }
    if !host_ok(req.header("Host")) { return (403, "text/plain", b"Forbidden".to_vec()); }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") => (200, "text/html; charset=utf-8", PAGE.as_bytes().to_vec()),
        ("GET", "/screen") => {
            let s = screen();
            let mut info = serde_json::json!({"waiting": s.is_some(), "text": s.clone().unwrap_or_default()});
            if s.is_some() {
                info["reason"] = option("@reason").into();
                info["command"] = option("@command").into();
            }
            (200, "application/json", info.to_string().into_bytes())
        }
        // other sites open in the phone's browser cannot send this header to us (the browser asks first, we never agree)
        ("POST", "/type") if req.header("X-Sudo-Page") == Some("1") => {
            if screen().is_none() { return (409, "text/plain", b"Conflict".to_vec()); }
            if type_in(&req.body) { (200, "text/plain", b"ok".to_vec()) } else { (200, "text/plain", b"failed".to_vec()) }
        }
        ("POST", _) => (403, "text/plain", b"Forbidden".to_vec()),
        ("GET", _) => (404, "text/plain", b"Not Found".to_vec()),
        _ => (501, "text/plain", b"Not Implemented".to_vec()),
    }
}

fn serve(stream: TcpStream, allowed: &[IpAddr]) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut out = match stream.try_clone() { Ok(s) => s, Err(_) => return };
    let (status, ctype, body) = match read_request(&mut BufReader::new(stream)) {
        Ok(req) => respond(&req, allowed),
        Err(code) => (code, "text/plain", b"Bad request".to_vec()),
    };
    let reason = match status { 200 => "OK", 403 => "Forbidden", 404 => "Not Found", 409 => "Conflict", 413 => "Payload Too Large",
                                431 => "Request Header Fields Too Large", 501 => "Not Implemented", _ => "Bad Request" };
    let head = format!("HTTP/1.0 {status} {reason}\r\nContent-Type: {ctype}\r\nCache-Control: no-store\r\n\
                        Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
    let _ = out.write_all(head.as_bytes()).and_then(|_| out.write_all(&body));
}

fn main() {
    let file = format!("{}/.config/phone-sudo/phones", std::env::var("HOME").unwrap_or_default());
    let allowed = Arc::new(phones(&std::fs::read_to_string(&file).unwrap_or_default(), &file));
    LAST.store(now(), Ordering::Relaxed);
    let listener = if std::env::var("LISTEN_FDS").as_deref() == Ok("1") {
        // started by phone-sudo-web.socket when the page is opened: give the memory back after 5 minutes without visits
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(30));
            if now().saturating_sub(LAST.load(Ordering::Relaxed)) >= 300 { std::process::exit(0); }
        });
        unsafe { TcpListener::from_raw_fd(3) }
    } else {
        TcpListener::bind("127.0.0.1:7682").expect("port 7682 is in use")
    };
    for stream in listener.incoming().flatten() {
        let allowed = allowed.clone();
        std::thread::spawn(move || serve(stream, &allowed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn req(text: &str) -> Result<Request, u16> { read_request(&mut BufReader::new(text.as_bytes())) }
    #[test]
    fn phones_list() {
        assert_eq!(phones("# mine\n100.64.0.1  # pixel\n\nnot-an-ip\nfd7a::1\n", "f"),
                   ["100.64.0.1".parse::<IpAddr>().unwrap(), "fd7a::1".parse().unwrap()]);
    }
    #[test]
    fn requests() {
        let r = req("POST /type HTTP/1.1\r\nx-sudo-page: 1\r\nContent-Length: 3\r\n\r\nabcdef").unwrap();
        assert_eq!((r.method.as_str(), r.path.as_str(), r.body.as_slice(), r.header("X-Sudo-Page")), ("POST", "/type", &b"abc"[..], Some("1")));
        assert_eq!(req("POST /type HTTP/1.1\r\nContent-Length: 5000\r\n\r\n").err(), Some(413));
        assert_eq!(req("GET\r\n\r\n").err(), Some(400));
    }
    #[test]
    fn only_listed_phones() {
        let phone: IpAddr = "100.64.0.1".parse().unwrap();
        let get = |xff: &str| respond(&req(&format!("GET /nope HTTP/1.1\r\n{xff}\r\n\r\n")).unwrap(), &[phone]).0;
        assert_eq!(get("X-Forwarded-For: 1.2.3.4, 100.64.0.1"), 404);  // the last address is the one tailscale saw
        assert_eq!(get("X-Forwarded-For: 100.64.0.1, 1.2.3.4"), 403);
        assert_eq!(get("X-Forwarded-For: nonsense"), 403);
        assert_eq!(get("X-Nothing: 1"), 403);
        let post = respond(&req("POST /type HTTP/1.1\r\nX-Forwarded-For: 100.64.0.1\r\n\r\n").unwrap(), &[phone]).0;
        assert_eq!(post, 403);  // without the page's own header
    }
    #[test]
    fn only_our_host_names() {
        let phone: IpAddr = "100.64.0.1".parse().unwrap();
        let get = |host: &str| respond(&req(&format!("GET /nope HTTP/1.1\r\n{host}X-Forwarded-For: 100.64.0.1\r\n\r\n")).unwrap(), &[phone]).0;
        assert_eq!(get(""), 404);
        for ok in ["127.0.0.1:7682", "localhost", "[::1]:7682", "pc.tail1234.ts.net", "PC.tail1234.ts.net."] {
            assert_eq!(get(&format!("Host: {ok}\r\n")), 404, "{ok}");
        }
        for bad in ["evil.example", "evil.example:7682", "pc.tail1234.ts.net.evil.example", "ts.net.evil.example"] {
            assert_eq!(get(&format!("Host: {bad}\r\n")), 403, "{bad}");
        }
    }
}

const PAGE: &str = r###"<!doctype html><html lang="en"><head><meta charset="utf-8">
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
</script></body></html>"###;

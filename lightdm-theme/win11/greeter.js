// Windows 11-style sign-in for lightdm-webkit2-greeter (2.2.x API).
//
// Built so the login screen can never freeze:
// - keys, clicks and the clock work from the first moment, even before the
//   greeter's `lightdm` object exists (it can take many seconds on a cold boot);
// - every call into LightDM is guarded, and no error escapes to the greeter's
//   "theme error" dialog;
// - if signing in stalls, a watchdog brings back the password box;
// - if LightDM knows no users yet, a user-name box appears;
// - it talks to the greeter's native __LightDMGreeter object directly. The
//   greeter's own startup script (which normally creates window.lightdm) is
//   handed to WebKit without its end marker, so on some boots stray memory is
//   read past its end, it fails with "SyntaxError: Invalid character", and
//   window.lightdm never appears. The native object is there either way.
(function () {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
  const MONTHS = ["January", "February", "March", "April", "May", "June", "July",
                  "August", "September", "October", "November", "December"];
  const IDLE_BACK_TO_LOCK_MS = 60000;
  const SIGNIN_WATCHDOG_MS = 20000;   // desktop start after a correct password
  const AUTH_ATTEMPT_MS = 10000;      // LightDM must answer a password within this (tried twice)
  const API_WAIT_MS = 12000;          // no LightDM connection by then: reload the page
  const MAX_RELOADS = 3;

  let LD = null;          // the lightdm object, once the greeter provides it
  let user = null;        // selected LightDMUser, or {username} typed by hand
  let state = "lock";     // lock | signin | busy | error
  let promptReady = false;
  let pending = null;     // password typed before LightDM asked for it
  let idleTimer = null;
  let watchdog = null;
  let early = null;       // password submitted before LightDM was ready
  let pamMsg = null;      // LightDM's own message for this attempt, e.g. "The account is locked..."
  let attemptPw = null;   // the password being checked, kept only until LightDM answers
  let retried = false;    // this attempt was already restarted once
  let waited = 0;         // ms spent waiting for the LightDM connection
  let gaveUp = false;     // reloads did not help; told the user, still watching
  let chosen = null;      // desktop picked in the corner menu; null: the user's own
  let wakeKey = null;     // the key that lifted the lock screen, while it is held down

  // ---------- safety ----------
  function log(e) {
    try { console.log("[win11 greeter] " + (e && e.stack ? e.stack : e)); } catch (_) { /* ignore */ }
  }
  function safe(fn) {
    return function () {
      try { return fn.apply(this, arguments); } catch (e) { log(e); recover(); }
    };
  }
  // call a LightDM method without letting an exception escape
  function call(name, ...args) {
    if (!LD || typeof LD[name] !== "function") return undefined;
    try { return LD[name](...args); } catch (e) { log(e); return undefined; }
  }
  function prop(name, fallback) {
    if (!LD) return fallback;
    try { const v = LD[name]; return v === undefined || v === null ? fallback : v; } catch (e) { log(e); return fallback; }
  }
  window.addEventListener("error", (e) => { log(e.error || e.message); e.preventDefault(); return true; });
  window.addEventListener("unhandledrejection", (e) => { log(e.reason); e.preventDefault(); });

  // something went wrong mid-sign-in: show a message and a fresh password box
  function recover(message) {
    clearTimeout(watchdog);
    try {
      call("cancel_authentication");
      promptReady = false;
      pending = null;
      early = null;
      attemptPw = null;
      if (state === "lock") return;
      state = "error";
      $("errtext").textContent = message || "Something went wrong. Try again.";
      showForm("error");
      $("ok").focus();
    } catch (e) { log(e); }
  }

  // ---------- clock ----------
  const pad = (n) => String(n).padStart(2, "0");
  const tick = safe(function () {
    const d = new Date();
    $("time").textContent = pad(d.getHours()) + ":" + pad(d.getMinutes());
    $("date").textContent = DAYS[d.getDay()] + " " + d.getDate() + " " + MONTHS[d.getMonth()];
  });

  // ---------- users ----------
  function setAvatar(img, u) {
    img.onerror = () => { img.onerror = null; img.src = "avatar.svg"; };
    img.src = u && u.image ? u.image : "avatar.svg";
  }

  function users() {
    const list = prop("users", []);
    return Array.isArray(list) ? list.filter((u) => u && u.username) : [];
  }

  function pickUser() {
    const list = users();
    const hint = prop("select_user_hint", null);
    return list.find((u) => hint && u.username === hint) ||
           list.find((u) => u.logged_in) || list[0] || null;
  }

  // LightDM is ready but knows no users (none listed): ask for a name
  function needName() { return !user || !user.username; }
  function nameBoxShown() { return !!LD && needName(); }

  function showUser(u) {
    if (!u || !user || u.username !== user.username) chosen = null;
    user = u;
    $("name").textContent = u ? (u.display_name || u.username) : "";
    setAvatar($("avatar"), u);
    $("uname").classList.toggle("show", nameBoxShown());
    document.querySelectorAll(".user").forEach((el) =>
      el.classList.toggle("current", !!u && el.dataset.username === u.username));
    const cur = document.querySelector(".user.current");
    if (cur) cur.scrollIntoView({ block: "nearest" });
    buildDeskMenu();
  }

  function buildUserList() {
    const list = users();
    const box = $("users");
    box.innerHTML = "";
    if (list.length < 2) return;
    list.forEach((u) => {
      const b = document.createElement("button");
      b.className = "user";
      b.dataset.username = u.username;
      const img = document.createElement("img");
      setAvatar(img, u);
      const span = document.createElement("span");
      span.textContent = u.display_name || u.username;
      b.append(img, span);
      b.addEventListener("click", safe(() => {
        if (state === "busy") return;
        showUser(u);
        backToPassword();
      }));
      box.append(b);
    });
  }

  // ---------- authentication ----------
  function startAuth() {
    promptReady = false;
    pending = null;
    pamMsg = null;
    if (!LD || needName()) return;          // starts later: when LightDM is ready / a name is typed
    if (prop("in_authentication", false)) call("cancel_authentication");
    call("authenticate", user.username);
  }

  function cancelAuth() {
    pending = null;
    promptReady = false;
    if (prop("in_authentication", false)) call("cancel_authentication");
  }

  window.show_prompt = safe(function (text, type) {
    if (type === "text") {
      // LightDM asks for a user name (only when we started without one)
      if (user && user.username) call("respond", user.username);
      return;
    }
    promptReady = true;
    if (pending !== null) {
      const p = pending;
      pending = null;
      promptReady = false;
      call("respond", p);
    }
  });
  window.show_message = safe(function (text) {
    if (text) pamMsg = text;
  });
  window.autologin_timer_expired = function () {};
  window.authentication_complete = safe(function () {
    clearTimeout(watchdog);
    attemptPw = null;
    if (prop("is_authenticated", false)) {
      state = "busy";
      showForm("welcome");
      const s = sessionKey();
      setTimeout(safe(() => {
        const ok = typeof LD.start_session_sync === "function" ? call("start_session_sync", s)
                 : typeof LD.start_session === "function" ? call("start_session", s)
                 : call("login", prop("authentication_user", user.username), s);
        if (ok === false) {
          recover("Couldn't start your desktop. Try again.");
        } else {
          // the greeter closes once the desktop starts; if it doesn't, let the user retry
          watchdog = setTimeout(() => recover("Your desktop didn't start. Try again."), SIGNIN_WATCHDOG_MS);
        }
      }), 30);   // just long enough to paint "Welcome"
    } else {
      state = "error";
      $("errtext").textContent = pamMsg || "The password is incorrect. Try again.";
      showForm("error");
      $("ok").focus();
    }
  });

  const submit = safe(function () {
    const v = $("pw").value;
    if (!v || state !== "signin") return;
    state = "busy";
    setReveal(false);
    showForm("welcome");
    clearTimeout(watchdog);
    attemptPw = v;
    retried = false;
    watchdog = setTimeout(authTimeout, AUTH_ATTEMPT_MS);
    if (!LD) {           // still starting up: sign in as soon as LightDM is ready
      early = v;
      return;
    }
    if (needName()) {
      const name = $("uname").value.trim();
      if (!name) {
        recover("Type your user name and password.");
        return;
      }
      user = { username: name, display_name: name };
    }
    if (!prop("in_authentication", false) || prop("authentication_user", null) !== user.username) {
      startAuth();
    }
    if (promptReady) {
      promptReady = false;
      call("respond", v);
    } else {
      pending = v;
    }
  });

  // LightDM did not answer in time: start this sign-in over once with the same
  // password (a fresh PAM conversation), then give up with a message
  function authTimeout() {
    if (!retried && LD && attemptPw !== null && state === "busy") {
      retried = true;
      log("no answer from LightDM, starting the sign-in again");
      const v = attemptPw;
      startAuth();
      if (promptReady) { promptReady = false; call("respond", v); } else pending = v;
      watchdog = setTimeout(authTimeout, AUTH_ATTEMPT_MS);
      return;
    }
    recover(LD ? "Signing in took too long. Try again."
               : "The sign-in service isn't ready yet. Try again in a moment.");
  }

  // ---------- screens ----------
  function showForm(name) {
    ["pw", "welcome", "error"].forEach((f) => $("form-" + f).classList.toggle("show", f === name));
    if (name === "welcome") {
      // the spinner's angle follows the clock, so the desktop cover (session-cover) takes it over without a jump
      const sp = document.querySelector("#form-welcome .spinner");
      sp.style.animationDelay = -(Date.now() % 900) + "ms";
      sp.style.animationName = "none"; void sp.offsetWidth; sp.style.animationName = "";
    }
  }

  function updateGo() {
    const has = $("pw").value.length > 0;
    $("go").classList.toggle("show", has);
    $("eye").classList.toggle("show", has);
    if (!has) setReveal(false);
  }

  // the eye button: show the typed password as text, click again to hide it
  function setReveal(on) {
    $("pw").type = on ? "text" : "password";
    $("pw").classList.toggle("revealed", on);
    $("eye").classList.toggle("on", on);
    $("eye").title = on ? "Hide password" : "Show password";
  }

  function focusFirst() {
    const box = nameBoxShown() && !$("uname").value.trim() ? $("uname") : $("pw");
    setTimeout(() => { try { box.focus(); } catch (e) { log(e); } }, 30);
  }

  const backToPassword = safe(function () {
    clearTimeout(watchdog);
    state = "signin";
    $("pw").value = "";
    updateGo();
    showForm("pw");
    startAuth();
    focusFirst();
    armIdle();
  });

  const lift = safe(function () {
    if (state !== "lock") return;
    $("lock").classList.add("up");
    $("bgblur").classList.add("show");
    $("signin").classList.add("show");
    backToPassword();
  });

  const drop = safe(function () {
    if (state === "busy") return;
    cancelAuth();
    state = "lock";
    closeMenus();
    $("pw").value = "";
    updateGo();
    $("pw").blur();
    $("uname").blur();
    $("lock").classList.remove("up");
    $("bgblur").classList.remove("show");
    $("signin").classList.remove("show");
    clearTimeout(idleTimer);
  });

  function armIdle() {
    clearTimeout(idleTimer);
    idleTimer = setTimeout(() => {
      if (state === "signin" || state === "error") drop();
    }, IDLE_BACK_TO_LOCK_MS);
  }

  // ---------- power menu ----------
  const ICONS = {
    sleep: '<svg viewBox="0 0 16 16" width="16" height="16"><path d="M13.5 10A6 6 0 0 1 6 2.5a6 6 0 1 0 7.5 7.5z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/></svg>',
    shutdown: '<svg viewBox="0 0 16 16" width="16" height="16"><path d="M5 3.9a5.6 5.6 0 1 0 6 0M8 2v5.5" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/></svg>',
    restart: '<svg viewBox="0 0 16 16" width="16" height="16"><path d="M13.3 8A5.3 5.3 0 1 1 11.6 4.1M12 1.8v2.6H9.4" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/></svg>',
  };

  // ---------- desktop menu ----------
  function sessions() {
    const list = prop("sessions", []);
    return Array.isArray(list) ? list.filter((s) => s && s.key) : [];
  }
  // the desktop that starts: the one picked here, else the user's last one, else LightDM's default,
  // skipping any that is no longer installed
  function sessionKey() {
    const list = sessions();
    const known = (k) => k && (!list.length || list.some((s) => s.key === k));
    return [chosen, user && user.session, prop("default_session", null)].find(known) ||
           (list[0] && list[0].key) || "xfce";
  }
  const CHECK = '<svg viewBox="0 0 16 16" width="16" height="16"><path d="M3 8.5l3.2 3L13 4.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  const NO_CHECK = '<svg viewBox="0 0 16 16" width="16" height="16"></svg>';

  function buildDeskMenu() {
    const menu = $("deskmenu");
    menu.innerHTML = "";
    const list = sessions();
    const now = sessionKey();
    list.forEach((s) => {
      const b = document.createElement("button");
      b.className = "pitem";
      b.setAttribute("role", "menuitemradio");
      b.setAttribute("aria-checked", String(s.key === now));
      b.innerHTML = s.key === now ? CHECK : NO_CHECK;
      const span = document.createElement("span");
      span.textContent = s.name || s.key;
      b.append(span);
      b.addEventListener("click", safe((e) => {
        e.stopPropagation();
        if (state === "busy") return;
        chosen = s.key;
        closeMenus();
        buildDeskMenu();
        focusFirst();
      }));
      menu.append(b);
    });
    const cur = list.find((s) => s.key === now);
    $("desk").title = "Desktop: " + (cur ? cur.name || cur.key : now);
    // a user who is already signed in goes back to their running desktop (the lock screen): nothing to pick
    const pick = list.length > 1 && !(user && user.logged_in);
    $("desk").style.display = pick ? "" : "none";
    if (!pick) menu.classList.remove("show");
  }

  function buildPowerMenu() {
    const menu = $("powermenu");
    menu.innerHTML = "";
    const items = [
      ["sleep", "Sleep", prop("can_suspend", false), "suspend"],
      ["shutdown", "Shut down", prop("can_shutdown", false), "shutdown"],
      ["restart", "Restart", prop("can_restart", false), "restart"],
    ];
    items.forEach(([icon, label, ok, action]) => {
      if (!ok) return;
      const b = document.createElement("button");
      b.className = "pitem";
      b.innerHTML = ICONS[icon];
      const span = document.createElement("span");
      span.textContent = label;
      b.append(span);
      b.addEventListener("click", safe((e) => { e.stopPropagation(); closeMenus(); call(action); }));
      menu.append(b);
    });
    $("power").style.display = menu.children.length ? "" : "none";
  }
  const MENUS = ["powermenu", "deskmenu"];
  function closeMenus() { MENUS.forEach((m) => $(m).classList.remove("show")); }
  function menuOpen() { return MENUS.some((m) => $(m).classList.contains("show")); }
  // open one corner menu, closing the other
  function toggleMenu(id) {
    const open = $(id).classList.contains("show");
    closeMenus();
    $(id).classList.toggle("show", !open);
  }

  // ---------- input ----------
  function wire() {
    document.addEventListener("keydown", safe((e) => {
      armIdle();
      if (state === "lock" || e.code === wakeKey) {   // that key only wakes the screen: it is never typed, as in Windows
        e.preventDefault();
        if (state === "lock") wakeKey = e.code;
        lift();
        return;
      }
      if (e.key === "Escape") {
        if (menuOpen()) closeMenus();
        else drop();
        return;
      }
      if (state === "error" && (e.key === "Enter" || e.key === " ")) {
        e.preventDefault();
        backToPassword();
      }
    }));
    document.addEventListener("keyup", () => { wakeKey = null; });
    $("lock").addEventListener("mousedown", () => lift());
    $("lock").addEventListener("wheel", () => lift());
    document.addEventListener("mousemove", () => { if (state !== "lock") armIdle(); });

    $("uname").addEventListener("keydown", safe((e) => {
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        if ($("uname").value.trim()) $("pw").focus();
      }
    }));
    $("pw").addEventListener("keydown", (e) => { if (e.key === "Enter") submit(); });
    $("pw").addEventListener("input", safe(updateGo));
    $("go").addEventListener("click", submit);
    // keep the typing cursor in the password box when the eye is clicked
    $("eye").addEventListener("mousedown", (e) => e.preventDefault());
    $("eye").addEventListener("click", safe(() => {
      setReveal($("pw").type === "password");
      $("pw").focus();
    }));
    $("ok").addEventListener("click", backToPassword);

    $("power").addEventListener("click", safe((e) => { e.stopPropagation(); toggleMenu("powermenu"); }));
    $("desk").addEventListener("click", safe((e) => { e.stopPropagation(); toggleMenu("deskmenu"); }));
    $("signin").addEventListener("mousedown", safe((e) => {
      if (!$("corner").contains(e.target)) closeMenus();
      if (state === "signin" && e.target.tagName !== "BUTTON" && e.target.tagName !== "INPUT") {
        setTimeout(() => focusFirst(), 0);
      }
    }));
  }

  // ---------- start ----------
  // LightDM's object can appear long after the page (the greeter itself waits
  // up to a minute), so keep checking instead of giving up.
  const attach = safe(function () {
    const api = window.__LightDMGreeter || window.lightdm;
    if (!api) {
      waited += 150;
      if (waited >= API_WAIT_MS && !gaveUp) noConnection();
      setTimeout(attach, 150);
      return;
    }
    LD = api;
    if (gaveUp && state === "error") backToPassword();   // it showed up late after all
    buildUserList();
    showUser(pickUser());
    buildPowerMenu();
    if (early !== null && !needName()) {      // a password was typed while starting up
      const v = early;
      early = null;
      startAuth();
      if (promptReady) { promptReady = false; call("respond", v); } else pending = v;
    } else if (early !== null) {
      recover("Type your user name and password.");
    } else if (state === "signin") {
      startAuth();                             // the user is already at the password box
    }
    // the user list can fill in a little later on a cold boot
    let checks = 0;
    const refill = safe(function () {
      if (needName() && users().length && !$("uname").value.trim() && state !== "busy") {
        buildUserList();
        showUser(pickUser());
        if (state === "signin") startAuth();
      }
      if (needName() && ++checks < 30) setTimeout(refill, 1000);
    });
    setTimeout(refill, 1000);
  });

  // no LightDM object after API_WAIT_MS: reload the page (the greeter injects it
  // again on every load), a few times; then say so and keep watching
  function noConnection() {
    const n = parseInt((location.hash.match(/r(\d+)/) || ["", "0"])[1], 10);
    if (n < MAX_RELOADS) {
      log("no LightDM connection after " + API_WAIT_MS + " ms, reloading (" + (n + 1) + ")");
      location.hash = "r" + (n + 1);
      location.reload();
      return;
    }
    gaveUp = true;
    if (state === "lock") lift();
    state = "error";
    $("errtext").textContent = "The sign-in service isn't responding. Press the power button to restart.";
    showForm("error");
  }

  const start = safe(function () {
    // fade in once the picture and the font are ready (or after 1.5 s), instead of a flat colour and then the picture
    const pic = new Image();
    pic.src = "bg.png";
    Promise.race([Promise.all([pic.decode(), document.fonts.ready]), new Promise((r) => setTimeout(r, 1500))])
      .catch(() => {}).then(() => document.body.classList.add("ready"));
    tick();
    setInterval(tick, 1000);
    showUser(null);
    buildPowerMenu();
    wire();
    // the mock lightdm object, only in a normal browser opened with ?preview
    if (!window.lightdm && /[?&]preview\b/.test(location.search)) {
      const s = document.createElement("script");
      s.src = "mock.js";
      s.onload = attach;
      document.head.append(s);
    } else {
      attach();
    }
  });
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", start);
  else start();
})();

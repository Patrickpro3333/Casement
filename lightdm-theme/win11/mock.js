// Stand-in for the greeter's lightdm object, used only when the theme is
// opened in a normal browser with ?preview. The password "preview" succeeds.
(function () {
  if (window.lightdm || !/[?&]preview\b/.test(location.search)) return;
  const q = (k) => new RegExp("[?&]" + k + "\\b").test(location.search);
  // ?signedin: "User" is already signed in (the lock screen)
  const users = [{ username: "user", display_name: "User", image: "", session: "casement", logged_in: q("signedin") }];
  if (/[?&]preview=2\b/.test(location.search)) {
    users.push({ username: "guest", display_name: "Guest", image: "", session: "xfce", logged_in: false });
  }
  let auths = 0;
  const ld = {
    users, sessions: q("onesession") ? [{ key: "casement", name: "Casement" }]
      : [{ key: "casement", name: "Casement" }, { key: "xfce", name: "Xfce Session" }, { key: "xfce-wayland", name: "Xfce Session (Wayland)" }],
    default_session: "casement",
    select_user_hint: null, lock_hint: false, can_suspend: true, can_shutdown: true, can_restart: true,
    in_authentication: false, is_authenticated: false, authentication_user: null,
    authenticate(name) {
      ld.in_authentication = true; ld.authentication_user = name; ld.is_authenticated = false;
      // ?locked: like pam_faillock after 3 wrong tries; even the right password fails
      if (/[?&]locked\b/.test(location.search)) window.show_message("The account is locked due to 3 failed logins.", "error");
      // ?stall: LightDM never asks for the password; ?stallonce: only the first time
      auths += 1;
      if (q("stall") || (q("stallonce") && auths === 1)) return;
      setTimeout(() => window.show_prompt("Password: ", "password"), 50);
    },
    cancel_authentication() { ld.in_authentication = false; },
    respond(p) {
      setTimeout(() => {
        ld.in_authentication = false;
        ld.is_authenticated = p === "preview" && !/[?&]locked\b/.test(location.search);
        window.authentication_complete();
      }, 700);
    },
    start_session_sync(s) { document.title = "session started: " + s + " as " + ld.authentication_user; return true; },
    suspend() { document.title = "suspend"; },
    shutdown() { document.title = "shutdown"; },
    restart() { document.title = "restart"; },
  };
  // ?nousers: LightDM lists nobody; ?slow: the object appears after 8 s;
  // ?native: only the greeter's native object exists (its startup script failed, as on
  // the real greeter); ?noapi: neither ever appears; ?noapi=N: appears after N reloads
  if (q("nousers")) users.length = 0;
  const reloads = parseInt((location.hash.match(/r(\d+)/) || ["", "0"])[1], 10);
  const name = q("native") ? "__LightDMGreeter" : "lightdm";
  const m = location.search.match(/[?&]noapi=(\d+)/);
  if (q("noapi") && !(m && reloads >= +m[1])) { /* nothing */ }
  else if (q("slow")) setTimeout(() => { window[name] = ld; }, 8000);
  else window[name] = ld;
})();

"""Isolated installer and server integration test with real SixM headless clients."""
from http.cookiejar import CookieJar
from contextlib import closing
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import signal
import sqlite3
import subprocess as sp
import sys
import tempfile
import time
from urllib.request import build_opener, HTTPCookieProcessor, Request
from urllib.error import HTTPError, URLError

URL = "http://127.0.0.1:34120"
http = build_opener(HTTPCookieProcessor(CookieJar()))


def request(path, data=None, status=200, **headers):
    payload = None if data is None else json.dumps(data).encode()
    try:
        res = http.open(Request(URL + path, payload, {
            "Content-Type": "application/json", "X-SixAdmin": "1", **headers
        }), timeout=5)
    except HTTPError as exc:
        res = exc
    if res.status != status:
        raise AssertionError((path, res.status, status))
    return res


def action(kind, value="", key="", status=204):
    request("/api/action", dict(kind=kind, value=value, key=key), status).close()


def command(text, **kwargs):
    action("command", text, **kwargs)


def until(check, timeout=16):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        line = events.readline()
        if not line:
            raise RuntimeError("Event stream ended")
        if line.startswith(b"data: "):
            state = json.loads(line[6:])
            if check(state):
                return state
    raise TimeoutError((check, state["status"], len(state["resources"]),
                        [row[3:] for row in state["audit"][:5]],
                        any("stopping;" in line for _, line in state["logs"])))


def logged(text):
    return until(lambda s: any(text in line for _, line in s["logs"]))


def bot(*args):
    proc = sp.Popen([server, "bot", "127.0.0.1:39148", "--key", "test.key",
                     "--name", "River", "--seconds", "90", *args], cwd=root,
                    stdout=sp.DEVNULL, stderr=sp.DEVNULL)
    bots.append(proc)
    return proc


def exercise():
    global events, http
    for _ in range(50):
        if panel.poll() is not None:
            raise RuntimeError("Could not start SixAdmin")
        try:
            request("/").close()
            break
        except URLError:
            time.sleep(.1)
    request("/api/events", status=401).close()
    request("/login", "bad", 403, Origin="https://invalid.example").close()
    request("/login", "bad", 401).close()
    time.sleep(1.1)
    request("/login", password).close()
    events = request("/api/events")
    until(lambda s: s["status"] == "Stopped")
    request("/api/status",status=404).close()
    assert json.load(request("/health"))["ok"]
    settings=until(lambda s:s["settings"])["settings"]
    settings["name"]="Preview"
    settings["world"]["people"]=0.75
    if "--native" in sys.argv:
        settings["admin_tag"].update(text="Staff",color="#1188ee",bold=True)
    action("settings",json.dumps(settings))
    until(lambda s:s["unconfirmed"] and s["name"]=="Preview")
    action("settings",json.dumps(settings),status=400)
    action("rollback")
    until(lambda s:not s["unconfirmed"])
    action("settings",json.dumps(settings))
    action("companion")
    action("companion",status=400)
    community=dict(enabled=True,brand="Test",tagline="",website="",discord="",logo="",address="",invite=False,names=False)
    action("community",json.dumps(community))
    action("schedule","04:10,05:10")
    action("backup_schedule","05:10/7",status=400)
    action("watchdog","on")
    action("permissions",'["world"]',"staff")
    action("permissions",'["operator"]',"staff",status=400)
    helper = dict(role="moderator", password=secrets.token_urlsafe(24))
    action("account_add", json.dumps(dict(helper, role="operator")), "limited", 400)
    action("account_add", json.dumps(helper), "limited")
    action("account_add", json.dumps(helper), "limited", 400)
    action("permissions", '["restart"]', "limited")
    until(lambda s: s["temporary"] == ["limited"])
    owner = http
    http = build_opener(HTTPCookieProcessor(CookieJar()))
    time.sleep(1.1)
    request("/login", dict(username="limited", password=helper["password"])).close()
    action("account_add", json.dumps(helper), "guest", 403)
    temporary = http
    http = owner
    action("account_revoke", "", "limited")
    action("account_revoke", "", "staff", 400)
    http = temporary
    request("/api/events", status=401).close()
    http = owner
    until(lambda s: "limited" not in s["team"] and "limited" not in s["grants"])
    print("PASS temporary account restrictions and session revocation")
    theme = {"font": "system", "size": 16, "accent": "#66e2bf"}
    action("appearance", json.dumps(theme))
    until(lambda s: s["appearance"] == theme)
    action("appearance", "{}", status=400)
    action("backup_schedule", "23:00/2", status=400)
    action("schedule", "25:00", status=400)
    action("schedule", "04:10")
    action("backup_schedule", "04:10/7", status=400)
    until(lambda s: s["daily"] == "04:10" and s["next"])
    with closing(sqlite3.connect((root / "sixadmin.sqlite3").as_uri() + "?mode=ro", uri=True)) as db:
        tables = {row[0] for row in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}
        assert tables == {"profiles", "visits", "journal", "metrics", "operations", "daily", "preferences", "reports", "report_events"}
        assert db.execute("SELECT time FROM daily WHERE id=1").fetchone() == ("04:10",)
    assert resource_db.read_bytes() == original_db
    print("PASS panel schema and schedule isolated from SixM resource database")
    action("schedule", "")
    until(lambda s: s["next"] is None)
    action("start")
    until(lambda s: s["status"] == "Running" and len(s["resources"]) > 0)
    snapshot = until(lambda s: s["resources"] and s["uptime"] >= 2)
    assert snapshot["settings"]["admin_tag"] == settings["admin_tag"]
    assert snapshot["fingerprint"] and not snapshot["invite"] and not snapshot["unconfirmed"]
    assert any(r["name"]=="sixadmin" and r["running"] for r in snapshot["resources"])
    assert snapshot["build"] and "bug" in snapshot["inventory"]
    action("autostart","off","../bug",400)
    action("autostart","off","bug")
    until(lambda s:not s["inventory"]["bug"] and any(r["name"]=="bug" and not r["running"] for r in s["resources"]))
    action("autostart","on","bug")
    action("plan",'{"time":"02:00","days":[8]}',status=400)
    action("plan",'{"time":"02:00","days":[1],"empty":true}')
    until(lambda s:s["plan"]["empty"])
    action("plan","{}")
    action("settings_restart",json.dumps(snapshot["settings"]))
    until(lambda s:s["queued"])
    action("cancel")
    action("world_save",json.dumps(dict(settings["world"],traffic=0.36)),snapshot["settings"]["revision"])
    until(lambda s:s["settings"]["world"]["traffic"]==0.36)
    action("world",json.dumps(settings["world"]))
    action("world",json.dumps(dict(settings["world"],traffic=2)),status=400)
    action("reach","home")
    action("reach","home\nadmin",status=400)
    print("PASS offline settings, rollback, world, companion, status and multi-schedule")
    if "--native" in sys.argv:
        assert snapshot["native_players"] and snapshot["native_resources"]
    if "--legacy" in sys.argv:
        assert not snapshot["native_players"] and not snapshot["native_resources"]
    print("PASS server adapter", "native" if snapshot["native_resources"] else "legacy")
    assert not snapshot["auto_update"]
    action("auto_update", "invalid", status=400)
    action("auto_update", "on")
    until(lambda s: s["auto_update"])
    due_update = ((int(time.time()) + 40 + 59) // 60) * 60
    action("schedule", time.strftime("%H:%M", time.gmtime(due_update)))
    scheduled = until(lambda s: s["updating"], 85)
    assert scheduled["next"] == due_update + 86400 and scheduled["restart"] is None
    assert any(row[3:] == ["Automatic SixM update", "Requested"] for row in scheduled["audit"])
    action("cancel_update")
    until(lambda s: not s["updating"] and s["next"] == due_update + 86400)
    action("schedule", "")
    action("auto_update", "off")
    until(lambda s: not s["auto_update"] and s["next"] is None)
    print("PASS automatic update handoff and cancellation")
    action("update")
    until(lambda s:s["updating"])
    action("restart","1",status=400)
    until(lambda s:s["status"]=="Running" and s["resources"] and not s["updating"] and
          any(row[3:]==["Server exit","Update restart"] for row in s["audit"]),65)
    print("PASS update lifecycle and supervisor relaunch on exit 75")
    action("backup", status=400)
    action("start", status=400)
    command("say hello\nwho everyone", status=400)
    command("db restore file", status=400)
    command("stop bug")
    until(lambda s: any(r["name"] == "bug" and not r["running"] for r in s["resources"]))
    command("start bug")
    until(lambda s: any(r["name"] == "bug" and r["running"] for r in s["resources"]))
    command("restart bug")
    logged("bug 1.1 restarted")
    print("PASS login, origin, command restrictions, start and resources")
    action("restart", "60")
    logged("server: Server restart in 60 seconds")
    until(lambda s:any("Server restart in 60 seconds" in row[1] for row in s["chat"]))
    action("cancel")
    logged("server: Server restart cancelled")
    first = bot("--walk","--die-every","4","--chat","/report Example","--chat-every","5") if "--native" in sys.argv else bot()
    player = until(lambda s: s["players"] and s["history"])["players"][0]
    key = player["key"]
    identity=str(player["id"])+":"+key
    action("warn","Slow down",identity)
    logged("SixAdmin notice sent")
    assert json.load(request("/api/archive?kind=warn"))[0][3]==key
    assert json.load(request("/api/archive?kind=sessions&key="+key))
    if "--native" in sys.argv:
        def timeline():
            return {r[2] for r in json.load(request("/api/archive?kind=timeline&key="+key))}
        field=until(lambda s:s["positions"] and s["reports"] and "respawn" in timeline(),25)
        assert field["positions"][0]["key"]==key
        assert {"death","respawn","join","warn","report"} <= timeline()
        report=field["reports"][0]
        assert report["text"]=="Example" and report["name"]=="River"
        rid=str(report["id"])
        action("report","claim",rid)
        action("report","claim",rid,400)
        action("report","note Reviewed",rid)
        action("report","close",rid)
        closed=until(lambda s:s["reports"][0]["closed"])
        assert len(closed["reports"][0]["events"])==3
        assert not any("[sixadmin] SA4 " in line for _,line in closed["logs"])
        action("report","reopen",rid)
        print("PASS native tag, positions, report lifecycle, deaths and respawns")
    assert json.load(request("/api/archive?kind=24h"))
    public=json.load(request("/api/status"))
    assert not public["durations"] and not public["players"] and not public["invite"] and not public["fingerprint"] and "logs" not in public
    action("community",json.dumps(dict(community,names=True,links=[["Docs","https://example.org"]])))
    until(lambda s:s["durations"].get(str(player["id"]),0)>0)
    public=json.load(request("/api/status"))
    assert public["durations"][0]>0 and public["players"]==["River"] and public["build"]
    assert public["links"]==[["Docs","https://example.org"]]
    action("community",json.dumps(community))
    action("admin_add","","1:stale",400)
    action("admin_add","",identity)
    until(lambda s:s["admins"])
    action("admin_remove","",identity)
    until(lambda s:not s["admins"])
    action("note", "test record", key)
    until(lambda s: s["history"][0]["note"] == "test record")
    owner_http, owner_events = http, events
    for name in ("watch", "staff"):
        http = build_opener(HTTPCookieProcessor(CookieJar()))
        time.sleep(1.1)
        request("/login", {"username": name, "password": team[name]["password"]}).close()
        events = request("/api/events")
        limited = until(lambda s: s["username"] == name)
        assert not limited["audit"] and not limited["history"] and not limited["address"]
        assert "chat" not in limited and "admins" not in limited and "settings" not in limited and "fingerprint" not in limited and "team" not in limited
        if name=="watch":
            assert "positions" not in limited and "reports" not in limited
            action("report","claim","1",403)
        elif "--native" in sys.argv:
            action("report","claim",rid)
            action("report","close",rid)
        request("/api/archive?kind=warn",status=403).close()
        action("world",json.dumps(settings["world"]),status=204 if name=="staff" else 403)
        action("permissions","[]","staff",403)
        action("stop", status=403)
        action("backup", status=403)
        action("restore", "a" * 32, status=403)
        assert not limited["backups"]
        action("schedule", "12:00", status=403)
        action("backup_schedule", "12:00/7", status=403)
        action("appearance", json.dumps(theme), status=403)
        assert limited["appearance"] == theme
        command("stop chat", status=403)
        if name == "watch":
            assert limited["online"] == 1 and not limited["players"] and not limited["logs"]
            command("bans", status=403)
        else:
            assert limited["players"][0]["key"] == key
            command("bans")
            logged("Nobody is banned")
        request("/api/logout", {}).close()
        request("/api/events", status=401).close()
        events.close()
    http, events = owner_http, owner_events
    until(lambda s: any(row[2:4] == ["staff", "bans"] for row in s["audit"]))
    print("PASS isolated sessions, roles, filtered streams, activity and schedule")
    target = "#" + str(player["id"])
    command("kick " + target, key="stale", status=400)
    command("whitelist add " + target, key=key)
    logged("Added invitation 1")
    command("whitelist remove 1")
    logged("Removed invitation 1")
    (root / "sixadmin-members.json").write_text(json.dumps({"42": "a"*64}))
    http = build_opener(HTTPCookieProcessor(CookieJar()))
    time.sleep(1.1)
    request("/login", dict(username="bridge", password=team["bridge"]["password"])).close()
    action("discord_invite", "missing", status=400)
    action("discord_invite", "43", status=400)
    action("discord_invite", "42")
    action("stop", status=403)
    command("whitelist on", status=403)
    command("ban #1", status=403)
    http = owner_http
    logged("Added invitation 2")
    command("whitelist remove 2")
    logged("Removed invitation 2")
    print("PASS mapped Discord role invitation and restricted service account")
    command("whitelist on")
    logged("Whitelist on")
    command("whitelist off")
    logged("Whitelist off")
    command("announce Test")
    logged("broadcast")
    command("kick " + target, key=key)
    until(lambda s: not s["players"])
    if "--native" in sys.argv:
        assert "kick" in timeline()
    first.wait(timeout=6)
    second = bot()
    player = until(lambda s: s["players"])["players"][0]
    command("ban #" + str(player["id"]) + " test", key=key)
    logged("ban 1)")
    second.wait(timeout=6)
    bot().wait(timeout=6)
    logged("refused: Banned")
    command("bans")
    logged("Ban 1: River")
    command("unban 1")
    logged("Removed ban 1")
    bot()
    until(lambda s: s["players"])
    print("PASS notes, whitelist, announcements, kick, ban, refused join and rejoin")
    action("restart", "2")
    until(lambda s: s["status"] == "Stopping")
    until(lambda s: s["status"] == "Running" and s["resources"])
    action("restart", "0")
    until(lambda s: s["status"] == "Stopping")
    until(lambda s: s["status"] == "Running" and s["resources"])
    if os.name != "nt":
        child = sp.check_output(["pgrep", "-P", str(panel.pid), "-x", "sixm-server"])
        os.kill(int(child), signal.SIGKILL)
        logged("Unexpected exit")
        until(lambda s: s["status"] == "Running" and s["resources"])
        print("PASS crash recovery")
    action("stop")
    until(lambda s: s["status"] == "Stopped")
    # Round-trip files with the real process stopped, including a real SQLite database.
    original = config.read_bytes()
    database = root / "data" / "sample.sqlite"
    database.parent.mkdir(exist_ok=True)
    conn = sqlite3.connect(database)
    conn.execute("create table values_test(v text)")
    conn.execute("insert into values_test values ('before')")
    conn.commit()
    conn.close()
    action("backup")
    point = until(lambda s: s["backups"])["backups"][0]["id"]
    saved = root / ".sixadmin-backups" / point / "files"
    assert not (saved / "sixm-server.key").exists() and not (saved / "sixadmin.sqlite3").exists()
    action("verify", point)
    action("restore", "../outside", status=400)
    config.write_bytes(original + b"\n# changed\n")
    extra = root / "resources" / "local-note.txt"
    extra.write_text("after")
    conn = sqlite3.connect(database)
    conn.execute("update values_test set v='after'")
    conn.commit()
    conn.close()
    action("restore", point)
    recovery = until(lambda s: len(s["backups"]) == 2)
    safety = next(b["id"] for b in recovery["backups"] if b["safety"])
    assert config.read_bytes() == original and not extra.exists()
    conn = sqlite3.connect(database)
    assert conn.execute("select v from values_test").fetchone()[0] == "before"
    conn.close()
    action("restore", safety)
    assert extra.read_text() == "after" and b"# changed" in config.read_bytes()
    (saved / "server.toml").write_text("corrupt")
    action("verify", point, status=400)
    action("restore", point, status=400)
    assert extra.read_text() == "after" and b"# changed" in config.read_bytes()
    action("start")
    until(lambda s: s["status"] == "Running" and s["resources"])
    bot()
    until(lambda s: s["players"])
    action("stop")
    until(lambda s: s["status"] == "Stopped")
    print("PASS snapshot, SQL round-trip, safety restore, tamper rejection and bot rejoin")
    action("start")
    until(lambda s: s["status"] == "Running")
    bot()
    until(lambda s: s["players"])
    due = (int(time.time()) + 70) // 60 * 60
    daily = time.strftime("%H:%M", time.gmtime(due))
    action("backup_schedule", daily + "/7")
    until(lambda s: s["backup_next"] == due and s["restart"] == due, 18)
    action("cancel")
    until(lambda s: s["backup_next"] == due + 86400 and not s["restart"])
    action("backup_schedule", daily + "/7")
    until(lambda s: s["restart"] == due)
    until(lambda s: s["status"] == "Stopping", 80)
    restored = until(lambda s: s["status"] == "Running" and s["resources"], 35)
    auto = next(b for b in restored["backups"] if b["automatic"])
    assert restored["backup_next"] == due + 86400 and restored["backup_keep"] == 7
    action("backup_schedule", "")
    action("stop")
    until(lambda s: s["status"] == "Stopped" and s["backup_next"] is None)
    action("verify", auto["id"])
    action("restore", auto["id"])
    print("PASS automatic backup, cancellation, relaunch, verification and restore")
    request("/api/logout", {}).close()
    request("/api/events", status=401).close()
    events.close()
    print("PASS delayed restart, cancel, restart, stop and logout")


with tempfile.TemporaryDirectory(prefix="SixAdmin QA ") as temp:
    root = Path(temp)
    suffix = ".exe" if os.name == "nt" else ""
    server = root / ("sixm-server" + suffix)
    shutil.copy2(sys.argv[1], server)
    sp.run([server, "init"], cwd=root, check=True, stdout=sp.DEVNULL)
    config = root / "server.toml"
    text = config.read_text()
    for field, value in [("bind", '"127.0.0.1:39148"'), ("who", '"home"'), ("open_port", "false")]:
        text, changes = re.subn(rf"^{field} = .*", f"{field} = {value}", text, flags=re.M)
        if changes != 1:
            raise ValueError(field)
    config.write_text(text)
    # A SixM resource can use the same table name with an incompatible schema.
    resource_db = root / "data" / "db" / "sixadmin.db"
    resource_db.parent.mkdir(parents=True, exist_ok=True)
    with closing(sqlite3.connect(resource_db)) as db:
        db.execute("CREATE TABLE daily (score INTEGER)")
        db.execute("INSERT INTO daily VALUES (42)")
        db.commit()
    original_db = resource_db.read_bytes()
    password = secrets.token_urlsafe(32)
    team = {"bridge":{"role":"bridge","password":secrets.token_urlsafe(24)},
            "watch": {"role":"viewer","password":secrets.token_urlsafe(24)},
            "staff": {"role":"moderator","password":secrets.token_urlsafe(24)}}
    bots = []
    installer = os.environ.get("TEST_INSTALLER", "target/release/sixadmin" + suffix)
    cmd = [installer, "--install", root]
    before = config.read_bytes()
    sp.run(cmd, check=True)
    assert config.read_bytes() == before
    installed = root / ("sixadmin" + suffix)
    assert sp.run(cmd, stderr=sp.PIPE).returncode != 0
    assert config.read_text() == text
    print("PASS portable install and overwrite protection")
    panel = sp.Popen([installed], cwd=root,
                     env=dict(os.environ, SIXM_SERVER_UPDATE="off", SIXADMIN_NO_BROWSER="1", SIXADMIN_PASSWORD=password,
                              SIXADMIN_TEAM=json.dumps(team)))
    try:
        exercise()
    finally:
        if os.name == "nt" and panel.poll() is None:
            # Release the disposable child image even if a test assertion fails.
            sp.run(["taskkill", "/T", "/F", "/PID", str(panel.pid)], stdout=sp.DEVNULL)
        else:
            panel.terminate()
        panel.wait(timeout=25)
        for client in bots:
            if client.poll() is None:
                client.terminate()
            client.wait(timeout=5)

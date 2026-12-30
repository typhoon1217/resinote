#!/usr/bin/env python3
"""Runs the built apps with made-up data and takes pictures of them, in look/. For a Mac after
ci/macos.sh and `ci/ios.sh simulator`; nobody's login is needed.  ci/apple-look.py macos|ios"""
import glob, json, os, pathlib, subprocess, sys, time

now = int(time.time())
config = {"auto_check_in": True}
notes = {
    "at": now - 120, "resin": 150, "resin_max": 200, "resin_full_at": now + 50 * 480, "realm": 1200, "realm_max": 2400,
    "realm_full_at": now + 90000, "tasks": 4, "tasks_max": 4, "tasks_claimed": False, "bosses_left": 2, "bosses_max": 3,
    "expeditions_max": 5, "expeditions": [now - 5, now - 5, now + 7000, now + 9000], "transformer_at": now + 200000,
}
role = lambda uid, name: {"uid": uid, "region": "os_asia", "nickname": name, "level": 60}
offer = lambda *codes, **k: {"codes": codes, "rewards": "Primogem*60;Mora*10000", "servers": "G", "found": "", "until": None} | k
tried = lambda outcome, **k: {"outcome": outcome, "at": now - 4000, "tries": 1, "next": now + 3000, "message": ""} | k
state = {
    "login": "good", "redeem_login": "good", "roles": [role("800000001", "여행자"), role("800000002", "Lumine")],
    "uid": "800000001", "accounts": {"800000001": {"notes": notes}}, "offers_at": now - 600, "checked_in": "2026-12-30",
    "offers": [offer("WAITING1"), offer("LATER1", "LATER2"), offer("DONE1"), offer("REFUSED1"), offer("CHINA1", servers="CN"),
               offer("OLD1", until="2020-01-01")],
    "attempts": {"800000001": {"LATER1": tried("later", message="In cooldown"), "DONE1": tried("redeemed"),
                               "REFUSED1": tried("refused", message="Redemption code expired")}},
}


def run(*command, **k):
    print("+", *command, flush=True)
    return subprocess.run(command, check=True, text=True, **k)


def files(folder):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "config.json").write_text(json.dumps(config))
    (folder / "state.json").write_text(json.dumps(state))


def alive(process, seconds):
    time.sleep(seconds)
    if process.poll() is not None:
        sys.exit(f"the program ended by itself: {process.returncode}")


def macos():
    folder = pathlib.Path("look/data").resolve()
    files(folder)
    point = "/tmp/resinote-dmg"
    run("hdiutil", "attach", "-quiet", "-nobrowse", "-mountpoint", point, glob.glob("dist/*.dmg")[0])
    program = f"{point}/resinote.app/Contents/MacOS/resinote"
    try:
        run("lipo", "-info", program)
        # the lock keeps the program's own worker from replacing the made-up state
        import fcntl
        lock = open(folder / "worker.lock", "w")
        fcntl.flock(lock, fcntl.LOCK_EX)
        app = subprocess.Popen([program], env=os.environ | {"RESINOTE_DIR": str(folder)})
        alive(app, 8)
        run("screencapture", "-x", "look/macos.png")
        app.terminate()
        app.wait(10)
    finally:
        run("hdiutil", "detach", "-quiet", "-force", point)


def ios():
    name = "com.typhoonplay.resinote"
    devices = json.loads(run("xcrun", "simctl", "list", "devices", "available", "-j", stdout=subprocess.PIPE).stdout)["devices"]
    phones = [d for system in sorted(devices) if "iOS" in system for d in devices[system] if d["name"].startswith("iPhone")]
    phone = phones[-1]["udid"]
    print(phones[-1]["name"])
    run("xcrun", "simctl", "bootstatus", phone, "-b", stdout=subprocess.DEVNULL)
    run("xcrun", "simctl", "install", phone, "target/ios-sim/resinote.app")
    home = run("xcrun", "simctl", "get_app_container", phone, name, "data", stdout=subprocess.PIPE).stdout.strip()

    def look(picture, *arguments, still=True):
        env = os.environ | ({"SIMCTL_CHILD_RESINOTE_STILL": "1"} if still else {})
        run("xcrun", "simctl", "launch", "--terminate-running-process", phone, name, *arguments, env=env)
        time.sleep(6)
        run("xcrun", "simctl", "io", phone, "screenshot", f"look/ios-{picture}.png")

    korean = ("-AppleLanguages", "(ko)")
    # first as a new user has it, with the worker running: it must look for codes by itself
    look("new", *korean, still=False)
    time.sleep(10)
    folder = pathlib.Path(home, "Library/Application Support/resinote")
    found = json.loads((folder / "state.json").read_text())
    print("codes found without a login:", len(found["offers"]), found["offers_problem"])
    run("xcrun", "simctl", "terminate", phone, name)
    files(folder)
    for tab, picture in enumerate(["now", "codes", "settings"]):
        look(picture, "-tab", str(tab), *korean)
    look("english-dark", "-tab", "0", "-look", "2", "-AppleLanguages", "(en)")
    for language in "ja", "zh-Hans", "zh-Hant":
        look(language, "-tab", "2", "-AppleLanguages", f"({language})")


os.chdir(pathlib.Path(__file__).parent.parent)
os.makedirs("look", exist_ok=True)
{"macos": macos, "ios": ios}[sys.argv[1]]()

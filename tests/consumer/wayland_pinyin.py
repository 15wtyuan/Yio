"""Native Wayland Fcitx control experiment. wtype sends only player keys."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from desktop_input_game import install


def run(kit, godot, out):
    report = {"passed": False, "samples": []}
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp)
        game = folder / "game"
        install(kit, game)
        command = [godot, "--display-driver", "wayland", "--audio-driver", "Dummy", "--verbose", "--path", game, "--", folder]
        with (out / "godot-wayland.log").open("w") as log:
            proc = subprocess.Popen(command, stdout=log, stderr=log, env={**os.environ, "WAYLAND_DEBUG": "client"})
            serial = 0
            def reply():
                path = folder / f"reply{serial}.json"
                deadline = time.monotonic() + (75 if serial == 0 else 15)
                while not path.is_file():
                    if proc.poll() is not None or time.monotonic() >= deadline:
                        raise RuntimeError(f"Godot reply {serial} missing, status {proc.poll()}")
                    time.sleep(.04)
                return json.loads(path.read_bytes())

            def query(op="snapshot", **kw):
                nonlocal serial
                serial += 1
                path = folder / f"cmd{serial}.json"
                temp = path.with_suffix(".tmp")
                temp.write_text(json.dumps({"op":op, **kw}))
                temp.replace(path)
                return reply()

            def wait_for(label, field, test, seconds=4):
                until = time.monotonic() + seconds
                while True:
                    state = query()
                    pair = {"field": state["fields"][field], "events": state["events"], "preedit": state["displayPreedit"]}
                    if test(pair):
                        report["samples"].append([label, pair])
                        return pair
                    if time.monotonic() >= until:
                        report["samples"].append(["failure-" + label, pair])
                        raise AssertionError(f"{label}: {pair}")
                    time.sleep(.05)

            def capture(name):
                subprocess.run(["grim", out / (name + ".png")], check=True, timeout=8)

            try:
                banner = reply()
                report.update(banner)
                assert banner["driver"].lower() == "wayland", banner
                for field, selected, suffix in [("limited", "旧", ""), ("sample", "中\né", "\nB")]:
                    base = "A" + selected + suffix
                    selection = [1, 1 + len(selected.encode())]
                    query("seed", id=field, value=base, selection=selection)
                    ready = wait_for(field + "-seed", field, lambda s: s["field"]["focus"] and s["field"]["selection"] == selection and s["field"]["value"] == base)
                    baselines = [e for e in ready["events"] if e[:2] == [field, "value"]]
                    subprocess.run(["fcitx5-remote", "-s", "pinyin"], check=True)
                    subprocess.run(["fcitx5-remote", "-o"], check=True)
                    assert subprocess.check_output(["fcitx5-remote", "-n"],text=True).strip() == "pinyin"
                    for key in ["Escape","space"]:
                        with subprocess.Popen(["wtype","-s","200","-P","n","-p","n","-s","120","-P","i","-p","i","-s","1800","-P",key,"-p",key,"-s","300"]) as keyboard:
                            before = wait_for(field + "-ni-before-" + key, field, lambda s: s["field"]["composition"] == "ni" and s["preedit"] == "ni")
                            assert before["field"]["value"] == base and before["field"]["selection"] == selection
                            assert [e for e in before["events"] if e[:2] == [field, "value"]] == baselines
                            capture(field + "-ni-before-" + key)
                            assert keyboard.wait(timeout=7) == 0
                        after = wait_for(field + "-" + key, field, lambda s: s["preedit"] == "" and s["field"]["composition"] == "" and (key == "Escape" or s["field"]["value"] != base))
                        assert after["field"]["focus"]
                        values = [e for e in after["events"] if e[:2] == [field, "value"]]
                        assert not [e for e in after["events"] if e[:2] == [field, "submitted"]]
                        if key == "Escape":
                            assert after["field"]["value"] == base and after["field"]["selection"] == selection and values == baselines
                        else:
                            value = after["field"]["value"]
                            candidate = value[1]
                            assert "\u3400" <= candidate <= "\u9fff" and value == "A" + candidate + suffix
                            assert after["field"]["selection"] == [1+len(candidate.encode())]*2
                            assert values == baselines + [[field,"value",value]]
                            assert ["window","key",True,0,0,ord(candidate)] in after["events"][len(before["events"]):]
                report["passed"] = True
            finally:
                (out / "wayland-ime.json").write_text(json.dumps(report, ensure_ascii=False, indent=2))
                proc.terminate()
                proc.wait(timeout=8)
    print("PASS native Wayland/Fcitx", [s[0] for s in report["samples"]])


if __name__ == "__main__":
    run(*(Path(x).resolve() for x in sys.argv[1:]))

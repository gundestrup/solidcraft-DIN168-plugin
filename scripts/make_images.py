#!/usr/bin/env python3
"""Renders the plugin's parts into images/ with a headless SolidCraft session.

Drives `solidcraft-cli mcp --headless` over JSON-RPC: for each shot it makes
a fresh design, builds the part through the real plugin entry (storage and
all), optionally cuts a section, and saves `screenshot`'s PNG. The images are
the workshop listing's gallery and the README's pictures — rerun this when
the geometry or the defaults change. Builds take minutes each; the whole
script is slow by design, not stuck.

    python3 scripts/make_images.py            # every shot
    python3 scripts/make_images.py ring lid   # only the named shots
"""
import base64
import json
import os
import subprocess
import sys
import tempfile

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
PLUGIN = os.path.join(ROOT, "dist", "din168")
IMAGES = os.path.join(ROOT, "images")
CLI = os.environ.get("SOLIDCRAFT_CLI", "/Applications/SolidCraft.app/Contents/MacOS/solidcraft-cli")


class Failed(Exception):
    pass


class Session:
    """A SolidCraft session without a window (cf. first-gear-maker's check_edit.py)."""

    def __init__(self, folder):
        args = [CLI, "mcp", "--headless", "--structured",
                "--allow-path", PLUGIN, "--allow-path", ROOT, "--allow-path", folder]
        self.process = subprocess.Popen(
            args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        self.sent = 0
        hello = {"protocolVersion": "2025-03-26", "capabilities": {},
                 "clientInfo": {"name": "make_images", "version": "1"}}
        self.request("initialize", hello)
        self.send({"method": "notifications/initialized", "params": {}})
        self.call("inspect_design", {"measure": False, "sketches": False})
        self.approval = self.run("plugin.inspect", path=PLUGIN)["approval"]

    def send(self, message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def request(self, method, params):
        self.sent += 1
        self.send({"id": self.sent, "method": method, "params": params})
        for line in self.process.stdout:
            reply = json.loads(line)
            if reply.get("id") == self.sent:
                if "error" in reply:
                    raise Failed(json.dumps(reply["error"]))
                return reply["result"]
        raise SystemExit("solidcraft-cli ended")

    def call(self, tool, arguments):
        result = self.request("tools/call", {"name": tool, "arguments": arguments})
        if result.get("isError"):
            raise Failed(" ".join(part.get("text", "") for part in result["content"]))
        return result

    def run(self, command, /, **params):
        result = self.call("call_command", {"id": command, "params": params})
        return result.get("structuredContent", {}).get("result", {})

    def entry(self, name, params):
        return self.run("plugin.run", path=PLUGIN, approval=self.approval, entry=name, params=params)["result"]

    def screenshot(self, path, **args):
        result = self.call("screenshot", args)
        for part in result.get("content", []):
            if part.get("type") == "image":
                with open(path, "wb") as fh:
                    fh.write(base64.b64decode(part["data"]))
                print("%s: %d bytes" % (path, os.path.getsize(path)))
                return
        raise Failed("screenshot returned no image: " + json.dumps(result)[:300])

    def close(self):
        self.process.stdin.close()
        self.process.wait()


def section_on_axis(session):
    """Cut the part along its axis: the round-thread profile shows in
    cross-section. Display-only — the model is untouched. `flip` keeps
    the half whose cut face the `front` view looks at."""
    session.run("inspect.section", plane="XZ", flip=True)


def designs():
    """Each design: the entry to build, then the shots taken of it in
    order — styling between shots is display-only, so one slow build
    serves them all. A shot is (name, styling, screenshot arguments)."""
    return [
        ("ring", "build-ring", {"inner_id": "GL36", "outer_id": "GL45"},
         [("ring", None, {"view": "iso"}),
          ("ring-section", section_on_axis, {"view": "front"})]),
        ("lid", "build-lid", {"inner_id": "GL45", "outer_id": "GL32"},
         [("lid", None, {"view": "iso"}),
          ("lid-section", section_on_axis, {"view": "front"})]),
        ("cap-GL125", "build-lid", {
            "inner_id": "GL125",
            "with_neck": False,
            "opening_diameter": 40,
            "skirt_height": 22,
        }, [
            ("cap-GL125", None, {"view": "iso"}),
            ("cap-GL125-section", section_on_axis, {"view": "front"}),
        ]),
        ("cap-GL45-closed", "build-lid", {
            "inner_id": "GL45",
            "with_neck": False,
            "opening_diameter": 0,
        }, [
            ("cap-GL45-closed", None, {"view": "iso"}),
            ("cap-GL45-closed-section", section_on_axis, {"view": "front"}),
        ]),
        ("duran-cap-closed", "build-lid", {
            "inner_id": "GL32",
            "inner_starts": 4,
            "inner_clearance": 0,
            "skirt_height": 21.8,
            "plate_thickness": 2.2,
            "cap_wall": 2.925,
            "with_neck": False,
            "opening_diameter": 0,
        }, [
            ("duran-cap-closed", None, {"view": "iso"}),
            ("duran-cap-closed-section", section_on_axis, {"view": "front"}),
        ]),
        ("duran-cap", "build-lid", {
            "inner_id": "GL32",
            "inner_starts": 4,
            "inner_clearance": 0,
            "skirt_height": 21.8,
            "plate_thickness": 2.2,
            "cap_wall": 2.925,
            "with_neck": False,
            "opening_diameter": 12.75,
        }, [
            ("duran-cap", None, {"view": "iso"}),
            ("duran-cap-section", section_on_axis, {"view": "front"}),
        ]),
    ]


def main():
    wanted = sys.argv[1:]
    os.makedirs(IMAGES, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        session = Session(tmp)
        for design, entry, params, shots in designs():
            shots = [(n, s, a) for n, s, a in shots if not wanted or n in wanted]
            if not shots:
                continue
            print("%s: building — minutes, not stuck" % design)
            session.run("file.new")
            session.entry(entry, params)
            session.run("browser.visibility", visible=False, folder="sketches")
            session.run("browser.visibility", visible=False, folder="construction")
            for name, style, args in shots:
                if style:
                    style(session)
                session.screenshot(os.path.join(IMAGES, name + ".png"), axes=False, grid=False, **args)
        session.close()


if __name__ == "__main__":
    main()

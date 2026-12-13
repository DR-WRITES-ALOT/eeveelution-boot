#!/usr/bin/env python3
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import tempfile
import time


ROOT = Path(__file__).resolve().parent.parent
ARCH = bytes.fromhex("facc15")
WINDOWS = bytes.fromhex("38bdf8")
ESP_GPT = "C12A7328-F81F-11D2-BA4B-00A0C93EC93B"


def run(*args, **kwargs):
    return subprocess.run(args, check=True, cwd=ROOT, **kwargs)


def await_condition(condition, description, timeout=20):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if condition():
            return
        time.sleep(0.2)
    raise AssertionError(f"Timed out waiting for {description}")


def make_esp(disk, files):
    run("truncate", "-s", "66M", disk)
    table = f"label: gpt\nstart=2048, size=131072, type={ESP_GPT}\n"
    run("sfdisk", disk, input=table, text=True, stdout=subprocess.DEVNULL)
    fat = f"{disk}@@1048576"
    run("mformat", "-i", fat, "-T", "131072", "-F", "::")
    directories = sorted({parent for path in files for parent in Path(path).parents if parent != Path(".")})
    for parent in directories:
        run("mmd", "-i", fat, f"::/{parent}")
    for destination, source in files.items():
        run("mcopy", "-i", fat, source, f"::/{destination}")


def build_fixtures(directory):
    custom = os.environ.get("QEMU_FIXTURE_DIR")
    if custom:
        directory = Path(custom).resolve()
    for name in ("arch_error", "arch", "windows"):
        out = directory / f"{name}.efi"
        if not custom:
            run(
                "rustc", "--target", "x86_64-unknown-uefi", "--edition", "2024",
                "-C", "panic=abort", "-C", "opt-level=z", "--cfg", f"fixture_{name}",
                ROOT / "tools/qemu_fixture.rs", "-o", out,
            )
        if not out.is_file():
            raise FileNotFoundError(out)
    return directory


class Monitor:
    def __init__(self, stream, capture):
        self.stream = stream
        self.capture = capture
        if "QMP" not in json.loads(stream.readline()):
            raise RuntimeError("Unexpected response from QEMU monitor")
        self.call("qmp_capabilities")

    def call(self, name, **args):
        request = json.dumps({"execute": name, "arguments": args}).encode() + b"\n"
        self.stream.write(request)
        while True:
            reply = json.loads(self.stream.readline())
            if "error" in reply:
                raise RuntimeError(reply["error"])
            if "return" in reply:
                return reply["return"]

    def key(self, key):
        self.call("human-monitor-command", **{"command-line": f"sendkey {key}"})

    def frame(self):
        self.call("screendump", filename=str(self.capture))
        magic, dimensions, maximum, pixels = self.capture.read_bytes().split(b"\n", 3)
        if (magic, maximum) != (b"P6", b"255"):
            raise ValueError("Expected a raw QEMU RGB screenshot")
        width, height = map(int, dimensions.split())
        return width, height, pixels

    def selected(self, color):
        width, height, pixels = self.frame()
        if (width, height) != (1920, 1080):
            return False
        start, end = ((height // 2 + y) * width * 3 for y in (50, 64))
        return pixels[start:end].count(color) >= 50

    def recovery(self):
        _, _, pixels = self.frame()
        return any(pixels.count(bytes([gray]) * 3) > 300 for gray in (152, 170, 191))

    def screenshot(self, env_name):
        directory = os.environ.get("QEMU_SCREENSHOTS")
        if directory:
            path = Path(directory).resolve() / (env_name + ".png")
            path.parent.mkdir(parents=True, exist_ok=True)
            self.call("screendump", filename=str(path), format="png")


def check_vm(directory, env, scenario, disk=None):
    qmp = directory / "monitor"
    capture = directory / "screen.ppm"
    debug = directory / "boot.log"
    argv = ["bash", str(ROOT / "tools/run_qemu.sh"), "-display", "none"]
    argv += ["-qmp", f"unix:{qmp},server=on,wait=off", "-debugcon", f"file:{debug}"]
    if disk:
        argv += ["-drive", f"format=raw,file={disk}"]
    if env.get("QEMU_DATA_DIR"):
        argv += ["-L", env["QEMU_DATA_DIR"]]
    with subprocess.Popen(argv, cwd=ROOT, env=env, start_new_session=True) as vm:
        try:
            def ready():
                if vm.poll() is not None:
                    raise RuntimeError(f"QEMU exited with status {vm.returncode}")
                return qmp.exists()

            await_condition(ready, "QEMU monitor")
            with socket.socket(socket.AF_UNIX) as client:
                client.settimeout(10)
                client.connect(str(qmp))
                with client.makefile("rwb", buffering=0) as stream:
                    monitor = Monitor(stream, capture)
                    await_condition(lambda: monitor.selected(ARCH), "Arch highlighted at 1080p", 45)
                    monitor.screenshot(f"{scenario}-selection")
                    try:
                        if scenario == "chainload":
                            monitor.key("spc")
                            await_condition(lambda: b"ARCH FALLBACK STARTED" in debug.read_bytes(), "Arch UKI fallback")
                            data = debug.read_bytes()
                            assert data.index(b"ARCH CHILD RETURNED ERROR") < data.index(b"ARCH FALLBACK STARTED")
                            await_condition(monitor.recovery, "returned Arch loader")
                            monitor.key("ret")
                            await_condition(lambda: monitor.selected(ARCH), "resume Arch selection")
                        elif scenario == "missing":
                            monitor.key("spc")
                            await_condition(monitor.recovery, "missing Arch loader")
                            monitor.key("ret")
                            await_condition(lambda: monitor.selected(ARCH), "resume Arch selection")

                        monitor.key("right")
                        await_condition(lambda: monitor.selected(WINDOWS), "Windows highlight with Right")
                        monitor.key("a")
                        await_condition(lambda: monitor.selected(ARCH), "Arch highlight with A")
                        monitor.key("d")
                        await_condition(lambda: monitor.selected(WINDOWS), "Windows highlight with D")
                        monitor.key("ret")
                        if scenario == "chainload":
                            await_condition(lambda: b"WINDOWS LOADER STARTED" in debug.read_bytes(), "Windows chainload")
                        await_condition(monitor.recovery, f"Windows {scenario} recovery")
                        monitor.screenshot(f"{scenario}-recovery")
                        if scenario == "invalid":
                            previous = monitor.frame()
                            monitor.key("esc")
                            await_condition(lambda: monitor.frame() != previous, "exit from recovery to firmware")
                        else:
                            monitor.key("spc")
                            await_condition(lambda: monitor.selected(WINDOWS), "resume Windows selection")
                            monitor.key("left")
                            await_condition(lambda: monitor.selected(ARCH), "Arch highlight with Left")
                            monitor.key("esc")
                            await_condition(lambda: not monitor.selected(ARCH), "exit from selector to firmware")
                    except Exception:
                        monitor.screenshot(f"{scenario}-debug")
                        raise
                    finally:
                        monitor.call("quit")
            print(f"PASS {scenario} at 1920x1080", flush=True)
        finally:
            try:
                vm.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(vm.pid, signal.SIGTERM)
                vm.wait(timeout=5)


def main():
    env = os.environ.copy()
    if not env.get("EFI_BINARY"):
        run("cargo", "build-uefi")
        target_dir = Path(env.get("CARGO_TARGET_DIR", ROOT / "target"))
        env["EFI_BINARY"] = str(ROOT / target_dir / "x86_64-unknown-uefi/release/bootloader.efi")
    with tempfile.TemporaryDirectory(prefix="eeveelution-boot-") as temp:
        root = Path(temp)
        fixtures = build_fixtures(root)
        invalid = root / "not-an-efi.bin"
        invalid.write_bytes(b"This file is deliberately not an EFI application.\n")
        cases = {
            "missing": {},
            "chainload": {
                "EFI/systemd/systemd-bootx64.efi": invalid,
                "EFI/arch/grubx64.efi": fixtures / "arch_error.efi",
                "EFI/Linux/arch-linux.efi": fixtures / "arch.efi",
                "EFI/Microsoft/Boot/bootmgfw.efi": fixtures / "windows.efi",
            },
            "invalid": {"EFI/Microsoft/Boot/bootmgfw.efi": invalid},
        }
        for scenario, files in cases.items():
            directory = root / scenario
            directory.mkdir()
            disk = directory / "fixture.img" if files else None
            if disk:
                make_esp(disk, files)
            check_vm(directory, env, scenario, disk)


if __name__ == "__main__":
    main()

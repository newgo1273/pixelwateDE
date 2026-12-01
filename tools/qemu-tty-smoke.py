#!/usr/bin/env python3
"""Build the Debian live ISO and verify PixelwateDE is visible in headless QEMU."""

from __future__ import annotations

import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
BOOT_TIMEOUT_SECONDS = 300
POLL_INTERVAL_SECONDS = 5


def require_commands() -> None:
    missing = [
        command
        for command in ("sudo", "qemu-system-x86_64", "tesseract")
        if shutil.which(command) is None
    ]
    if missing:
        raise RuntimeError(f"Missing required commands: {', '.join(missing)}")
    try:
        import PIL  # noqa: F401
    except ImportError as error:
        raise RuntimeError("Missing Python dependency: Pillow (python3-pil)") from error


def qemu_log_tail(log_path: Path) -> str:
    try:
        return "\n".join(log_path.read_text(errors="replace").splitlines()[-80:])
    except OSError:
        return "(QEMU log unavailable)"


def monitor_command(monitor_path: Path, command: str) -> str:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as monitor:
        monitor.settimeout(5)
        monitor.connect(str(monitor_path))
        response = bytearray()
        while b"(qemu)" not in response:
            chunk = monitor.recv(4096)
            if not chunk:
                raise RuntimeError("QEMU monitor closed before its prompt")
            response.extend(chunk)
        monitor.sendall(command.encode("utf-8") + b"\n")
        while True:
            chunk = monitor.recv(4096)
            if not chunk:
                break
            response.extend(chunk)
            if b"(qemu)" in response[response.find(b"(qemu)") + 6 :]:
                break
        return response.decode("utf-8", errors="replace")


def screenshot_text(screenshot: Path) -> str:
    from PIL import Image

    with Image.open(screenshot) as image:
        scaled = image.convert("RGB").resize(
            (image.width * 3, image.height * 3), Image.Resampling.NEAREST
        )
        enlarged = screenshot.with_suffix(".scaled.png")
        scaled.save(enlarged)
    try:
        result = subprocess.run(
            ["tesseract", str(enlarged), "stdout", "--psm", "11"],
            check=True,
            capture_output=True,
            text=True,
            timeout=30,
        )
    finally:
        enlarged.unlink(missing_ok=True)

    return "".join(character for character in result.stdout.upper() if character.isalnum())


def desktop_is_visible(text: str) -> bool:
    return "PIXELWATEDE" in text and "TTYPIXELDESKTOP" in text


def is_live_boot_menu(text: str) -> bool:
    return "LIVESYSTEMAMD64" in text and "CMDLINEENTER" in text


def run() -> None:
    require_commands()
    diagnostics_env = os.environ.get("QEMU_SMOKE_ARTIFACTS")
    diagnostics = (
        Path(diagnostics_env)
        if diagnostics_env
        else Path(tempfile.mkdtemp(prefix="pixelwatede-qemu-diagnostics-"))
    )
    diagnostics.mkdir(parents=True, exist_ok=True)
    print(f"QEMU diagnostics directory: {diagnostics}")

    with tempfile.TemporaryDirectory(prefix="pixelwatede-qemu-") as temporary:
        temp = Path(temporary)
        iso_path = temp / "debian-live.iso"
        subprocess.run(
            [
                "sudo",
                "env",
                f"OUTPUT={iso_path}",
                "/bin/bash",
                str(ROOT / "build_debian_live.sh"),
            ],
            cwd=ROOT,
            check=True,
        )

        monitor_path = temp / "qemu-monitor.sock"
        log_path = diagnostics / "qemu.log"
        screenshot_path = diagnostics / "screen.ppm"
        ocr_path = diagnostics / "screen.txt"
        with log_path.open("wb") as qemu_log:
            qemu = subprocess.Popen(
                [
                    "qemu-system-x86_64",
                    "-machine",
                    "accel=tcg",
                    "-m",
                    "4096",
                    "-smp",
                    "2",
                    "-vga",
                    "std",
                    "-display",
                    "none",
                    "-monitor",
                    f"unix:{monitor_path},server,nowait",
                    "-cdrom",
                    str(iso_path),
                    "-boot",
                    "order=d",
                    "-no-reboot",
                    "-nic",
                    "none",
                ],
                cwd=ROOT,
                stdout=qemu_log,
                stderr=subprocess.STDOUT,
            )
            deadline = time.monotonic() + BOOT_TIMEOUT_SECONDS
            last_monitor_error = "QEMU monitor is not ready yet"
            last_ocr_text = ""
            boot_key_sent = False
            try:
                while time.monotonic() < deadline:
                    if qemu.poll() is not None:
                        raise RuntimeError(
                            f"QEMU exited early with status {qemu.returncode}; "
                            f"QEMU output:\n{qemu_log_tail(log_path)}"
                        )
                    try:
                        screenshot_path.unlink(missing_ok=True)
                        monitor_command(
                            monitor_path, f"screendump {screenshot_path}"
                        )
                        if screenshot_path.is_file():
                            last_ocr_text = screenshot_text(screenshot_path)
                            ocr_path.write_text(last_ocr_text, encoding="utf-8")
                        if not boot_key_sent and is_live_boot_menu(last_ocr_text):
                            boot_key_sent = True
                            (diagnostics / "boot-action.txt").write_text(
                                "Detected Debian live GRUB menu; sent Enter once.\n",
                                encoding="utf-8",
                            )
                            monitor_command(monitor_path, "sendkey ret")
                            print("Detected Debian live menu; sent Enter once.")
                        if screenshot_path.is_file() and desktop_is_visible(last_ocr_text):
                            print(
                                "QEMU smoke test passed: PixelwateDE desktop marker "
                                "is visible on the live tty."
                            )
                            return
                        last_monitor_error = "PixelwateDE desktop marker not visible yet"
                    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
                        last_monitor_error = str(error)
                    time.sleep(POLL_INTERVAL_SECONDS)
                raise RuntimeError(
                    f"PixelwateDE desktop was not detected within "
                    f"{BOOT_TIMEOUT_SECONDS}s ({last_monitor_error}); "
                    f"last screenshot OCR: {last_ocr_text or '(no text detected)'}; "
                    f"QEMU output:\n{qemu_log_tail(log_path)}"
                )
            finally:
                if qemu.poll() is None:
                    qemu.terminate()
                    try:
                        qemu.wait(timeout=10)
                    except subprocess.TimeoutExpired:
                        qemu.kill()
                        qemu.wait()


if __name__ == "__main__":
    try:
        run()
    except (OSError, RuntimeError, subprocess.CalledProcessError) as error:
        print(f"QEMU smoke test failed: {error}", file=sys.stderr)
        raise SystemExit(1) from error

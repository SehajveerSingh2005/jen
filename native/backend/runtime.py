"""Lazy, CPU-first llama-server lifecycle for the native development build."""
from pathlib import Path
import os
import socket
import secrets
import subprocess
import time
import threading
import httpx

from client import LLMClient, LLMError
try:
    from .assets import asset_root, legacy_root
except ImportError:
    from assets import asset_root, legacy_root


class LocalModel:
    def __init__(self, repo: Path, emit):
        self.repo = repo
        self.emit = emit
        self.process = None
        self.client = None
        self.lock = threading.RLock()
        self.timer = None

    def get(self):
        with self.lock:
            return self._get()

    def _get(self):
        if self.client and self.process and self.process.poll() is None:
            return self.client
        self.close()
        root = asset_root()
        legacy = legacy_root() or root
        model = Path(
            os.environ.get(
                "JEN_MODEL",
                str(root / "models/Qwen3.5-4B-Q4_K_M.gguf"),
            )
        )
        if not model.is_file():
            inherited = legacy / "models/Qwen3.5-4B-Q4_K_M.gguf"
            if inherited.is_file():
                model = inherited
        attempts = self._attempts(root, legacy, model)
        if not attempts:
            raise LLMError("Local model/runtime not found. Set JEN_MODEL and JEN_LLAMA_SERVER, or install the beta's Qwen model first.")
        errors = []
        for index, (binary, gpu_layers) in enumerate(attempts):
            try:
                return self._start(binary, model, gpu_layers)
            except Exception as error:  # noqa: BLE001 - fall back to the next runtime
                errors.append(str(error))
                self.close()
                if index + 1 < len(attempts):
                    self.emit("thinking", "GPU model unavailable; retrying on CPU…")
        raise LLMError(errors[-1] if errors else "The local model could not start.")

    def _attempts(self, root: Path, legacy: Path, model: Path) -> list[tuple[Path, int]]:
        """Prefer the installed Vulkan runtime, then fall back to CPU."""
        if not model.is_file():
            return []
        override = os.environ.get("JEN_LLAMA_SERVER")
        if override:
            binary = Path(override)
            if not binary.is_file():
                return []
            return [(binary, self._gpu_layers(binary))]
        vulkan_candidates = [
            root / "llama-vulkan/llama-server.exe",
            legacy / "llama-vulkan/llama-server.exe",
        ]
        vulkan = next((path for path in vulkan_candidates if path.is_file()), None)
        cpu_candidates = [
            root / "llama-cpu/llama-server.exe",
            self.repo / "src-tauri/llama-server-x86_64-pc-windows-msvc.exe",
            self.repo / "src-tauri/binaries/llama-server-x86_64-pc-windows-msvc.exe",
        ]
        cpu = next((path for path in cpu_candidates if path.is_file()), None)
        attempts = []
        if vulkan is not None:
            layers = self._gpu_layers(vulkan)
            if layers > 0:
                attempts.append((vulkan, layers))
        if cpu and cpu != vulkan:
            attempts.append((cpu, 0))
        return attempts

    @staticmethod
    def _gpu_layers(binary: Path) -> int:
        override = os.environ.get("JEN_GPU_LAYERS")
        if override is not None:
            try:
                return max(0, int(override))
            except ValueError:
                pass
        return 99 if "vulkan" in str(binary).lower() else 0

    def _start(self, binary: Path, model: Path, gpu_layers: int):
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            port = listener.getsockname()[1]
        self.emit(
            "thinking",
            "Loading the local model on GPU…" if gpu_layers > 0 else "Loading the local model on CPU…",
        )
        token = secrets.token_urlsafe(32)
        dlls = binary.parent if (binary.parent / "ggml.dll").is_file() else self.repo / "src-tauri/binaries"
        environment = {**os.environ, "PATH": str(binary.parent) + os.pathsep
            + str(dlls) + os.pathsep + os.environ.get("PATH", "")}
        environment.pop("GGML_BACKEND_PATH", None)
        if dlls != binary.parent:
            # The beta's development layout separates its EXE from the DLLs.
            # This override is a DLL FILE, not a directory. Use the portable CPU
            # backend rather than guessing which CPU-specific DLL is supported.
            environment["GGML_BACKEND_PATH"] = str(dlls / "ggml-cpu-x64.dll")
        self.process = subprocess.Popen([
            str(binary), "--model", str(model), "--host", "127.0.0.1", "--port", str(port),
            "--alias", "jen-local", "--ctx-size", "4096",
            "--n-gpu-layers", str(gpu_layers),
            "--threads", str(min(6, os.cpu_count() or 4)),
            "--api-key", token,
        ], cwd=str(binary.parent), env=environment,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            creationflags=subprocess.CREATE_NO_WINDOW)
        deadline = time.monotonic() + 120
        with httpx.Client(trust_env=False, timeout=1, headers={"Authorization": f"Bearer {token}"}) as health:
            while time.monotonic() < deadline:
                if self.process.poll() is not None:
                    self.close()
                    raise LLMError("The local model server exited during startup. Check the model and runtime paths.")
                try:
                    if health.get(f"http://127.0.0.1:{port}/health").status_code == 200:
                        self.client = LLMClient(f"http://127.0.0.1:{port}/v1", api_key=token, model="jen-local", timeout=60,
                            max_retries=0, trust_env=False,
                            extra_body={"chat_template_kwargs": {"enable_thinking": False}})
                        return self.client
                except httpx.HTTPError:
                    pass
                time.sleep(.2)
        self.close()
        raise LLMError("The local model did not become ready. Try again or choose a smaller model with JEN_MODEL.")

    def active(self):
        with self.lock:
            if self.timer:
                self.timer.cancel()
                self.timer = None

    def idle(self):
        with self.lock:
            self.active()
            if self.process:
                timer = threading.Timer(120, lambda: self._expire(timer))
                self.timer = timer
                self.timer.daemon = True
                self.timer.start()

    def _expire(self, timer):
        with self.lock:
            if self.timer is timer:
                self.close()

    def close(self):
        with self.lock:
            self.active()
            self._close()

    def _close(self):
        if self.process:
            if self.process.poll() is None:
                self.process.terminate()
                try:
                    self.process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    self.process.kill()
                    self.process.wait(timeout=3)
            self.process = None
        self.client = None

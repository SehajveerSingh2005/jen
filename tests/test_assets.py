"""First-run asset manifest and path checks; no large downloads."""
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys
import threading

sys.path.append(str(Path(__file__).resolve().parents[1] / "native" / "backend"))

import assets  # noqa: E402


def test_asset_manifest_has_unique_keys_and_real_checksums():
    assert len({asset.key for asset in assets.ASSETS}) == len(assets.ASSETS)
    assert all(len(asset.sha256) == 64 for asset in assets.ASSETS)
    assert all(asset.size > 0 for asset in assets.ASSETS)


def test_asset_root_honours_override(monkeypatch, tmp_path):
    monkeypatch.setenv("JEN_ASSET_DIR", str(tmp_path))
    assert assets.asset_root() == tmp_path


def test_ensure_assets_skips_verified_existing_files(monkeypatch, tmp_path):
    asset = assets.Asset("sample", "Sample", "https://invalid", "models/sample.bin", "0" * 64, 3)
    target = tmp_path / asset.relative
    target.parent.mkdir(parents=True)
    target.write_bytes(b"abc")
    monkeypatch.setattr(assets, "ASSETS", (asset,))
    monkeypatch.setattr(assets, "TOTAL_BYTES", asset.size)
    progress = []
    assert assets.ensure_assets(progress.append, tmp_path)
    assert [entry["phase"] for entry in progress] == ["ready"]
    assert progress[0]["percent"] == 100.0


def test_wake_model_is_available_in_the_source_tree():
    model = assets.wake_model()
    assert model is not None and model.is_file()


def test_download_resumes_and_verifies_the_checksum(tmp_path):
    payload = b"first-run asset payload"
    requests = []

    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.headers.get("Range"))
            start = int(self.headers.get("Range", "bytes=0-").split("=")[1].split("-")[0])
            body = payload[start:]
            self.send_response(206 if start else 200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        asset = assets.Asset(
            "sample",
            "Sample",
            f"http://127.0.0.1:{server.server_port}/sample.bin",
            "sample.bin",
            hashlib.sha256(payload).hexdigest(),
            len(payload),
        )
        partial = tmp_path / "sample.bin.partial"
        partial.write_bytes(payload[:7])
        assets._download(asset, tmp_path / "sample.bin", lambda _: None)
        assert (tmp_path / "sample.bin").read_bytes() == payload
        assert requests and requests[0] == "bytes=7-"
    finally:
        server.shutdown()
        server.server_close()


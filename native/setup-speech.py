"""Fetch the small local speech model from Vosk's official model host."""
from pathlib import Path
import shutil
import urllib.request
import zipfile

root = Path(__file__).resolve().parent
name = "vosk-model-small-en-us-0.15"
destination = root / "models"
model = destination / name
if (model / "am/final.mdl").is_file():
    print(f"Local speech model ready: {model}")
else:
    destination.mkdir(parents=True, exist_ok=True)
    archive = root / "target" / f"{name}.zip"
    archive.parent.mkdir(parents=True, exist_ok=True)
    print("Downloading the 40 MB local speech model…", flush=True)
    with urllib.request.urlopen(f"https://alphacephei.com/vosk/models/{name}.zip", timeout=60) as response:
        with archive.open("wb") as output:
            shutil.copyfileobj(response, output)
    with zipfile.ZipFile(archive) as bundle:
        for entry in bundle.infolist():
            target = (destination / entry.filename).resolve()
            if not target.is_relative_to(destination.resolve()) or not entry.filename.startswith(name + "/"):
                raise ValueError("Unexpected path in speech model archive")
        bundle.extractall(destination)
    if not (model / "am/final.mdl").is_file():
        raise RuntimeError("Incomplete speech model download")
    print(f"Local speech model ready: {model}")

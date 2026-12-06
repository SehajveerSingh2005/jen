"""Native capability registry and execution policy.

The Windows executors live in the existing sidecar's ``tools`` module. This
module is the native assistant's single source of truth for:

  - which capabilities exist, their category and risk;
  - the tool schemas the model is allowed to see;
  - argument validation and sensitive-action blocking;
  - native overrides where the beta executor does not fit the overlay shell.

Adding a command is one ``Capability`` entry (plus an executor if the sidecar
does not already provide one). The README capability list is built from here.
"""
from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime
from enum import Enum
from html import unescape
import os
from pathlib import Path
import sys
import time
from typing import Callable
import webbrowser

# The Windows executors live in the beta sidecar. The app and tests already
# put it on sys.path; do it here too so the catalog can be printed standalone.
_SIDECAR = Path(__file__).resolve().parents[2] / "src-tauri" / "sidecar"
if str(_SIDECAR) not in sys.path:
    sys.path.insert(0, str(_SIDECAR))

import tools as windows_tools
from tools import ExecutorContext, ToolResult

__all__ = [
    "Capability", "Category", "Risk", "ExecutorContext", "ToolResult",
    "CATALOG", "by_name", "schemas", "execute", "describe", "media_control",
]


class Category(str, Enum):
    APPS = "apps"
    MEDIA = "media"
    SYSTEM = "system"
    KEYBOARD = "keyboard"
    INFO = "info"
    MEMORY = "memory"
    POWER = "power"


class Risk(str, Enum):
    SAFE = "safe"          # reads, opens a page, or answers; no desktop mutation
    ACTIVE = "active"      # changes the running desktop (volume, windows, keys)
    SENSITIVE = "sensitive"  # power / destructive; opt-in only


@dataclass(frozen=True)
class Capability:
    name: str
    title: str
    summary: str
    category: Category
    risk: Risk
    parameters: dict
    executor: Callable[..., ToolResult]
    ready: bool = True
    requires_focus: bool = False
    note: str = ""

    def schema(self) -> dict:
        return {
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.summary,
                "parameters": self.parameters,
            },
        }


def _obj(props: dict | None = None, required: list[str] | None = None) -> dict:
    return {"type": "object", "properties": props or {}, "required": required or []}


def _str(desc: str, enum: list[str] | None = None) -> dict:
    value: dict = {"type": "string", "description": desc}
    if enum:
        value["enum"] = enum
    return value


_LEGACY = {tool.name: tool for tool in windows_tools.TOOLS}

# Native app list: known targets only, no Start-menu typing fallback.
_APPS = {
    name: target for name, target in windows_tools._APP_ALIASES.items()
    if name not in {"cmd", "command prompt"}
}
# Common names the beta alias table did not cover. Values are ShellExecute
# targets; Office apps are registered in App Paths when installed.
_APPS.update({
    "browser": "browser", "word": "winword", "excel": "excel",
    "powerpoint": "powerpnt", "outlook": "outlook", "teams": "msteams",
    "discord": "discord", "steam": "steam", "terminal": "wt",
    "powershell": "powershell", "control panel": "control",
})
KNOWN_APPS = frozenset(_APPS)


def _app_candidates(app: str) -> list[str]:
    key = app.lower().strip()
    target = _APPS.get(key, key)
    candidates = [
        path for path in windows_tools._known_app_paths().get(target, [])
        if os.path.exists(path)
    ]
    candidates.extend([target, app])
    return list(dict.fromkeys(candidates))


def _open_app(ctx: ExecutorContext, app: str = "") -> ToolResult:
    app = app.strip()
    key = app.lower()
    if not app:
        return ToolResult(False, "No app name given.", speak=True)
    if key not in _APPS:
        return ToolResult(
            False,
            "I can open a known app by name. Try Notepad, Calculator, Chrome or Settings.",
        )
    if ctx.dry_run:
        return ToolResult(True, f"Would open {app}.")
    if key == "browser":
        try:
            os.startfile("https://www.google.com")
            return ToolResult(True, "Opened your browser.")
        except OSError:
            return ToolResult(False, "Couldn't open your browser.")
    for target in _app_candidates(app):
        try:
            os.startfile(target)
            return ToolResult(True, f"Opened {app}.")
        except OSError:
            continue
    return ToolResult(False, f"Couldn't open {app}.")


_MEDIA_KEYS = {
    "play": "playpause",
    "pause": "playpause",
    "toggle": "playpause",
    "resume": "playpause",
    "next": "nexttrack",
    "previous": "prevtrack",
    "prev": "prevtrack",
    "skip": "nexttrack",
    "stop": "stop",
}


def media_control(ctx: ExecutorContext, action: str = "toggle") -> ToolResult:
    """Use Windows media keys so any active player works, not just GSMTC."""
    action = action.strip().lower()
    key = _MEDIA_KEYS.get(action)
    if not key:
        return ToolResult(False, f"Unknown media action '{action}'.", speak=True)
    if ctx.dry_run:
        return ToolResult(True, f"Would send media command: {action}.")
    import pyautogui

    pyautogui.press(key)
    return ToolResult(True, "Done.")


def _youtube_video_id(song: str) -> str | None:
    """Resolve the first organic YouTube result without an API key."""
    import httpx
    import re
    from urllib.parse import quote_plus

    query = f"{song} official audio"
    response = httpx.get(
        "https://www.youtube.com/results?search_query=" + quote_plus(query),
        headers={
            "User-Agent": (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "
                "(KHTML, like Gecko) Chrome/124.0 Safari/537.36"
            ),
            "Accept-Language": "en-US,en;q=0.9",
        },
        timeout=12,
        follow_redirects=True,
    )
    response.raise_for_status()
    match = re.search(r'"videoId":"([A-Za-z0-9_-]{11})"', response.text)
    return match.group(1) if match else None


def _play_music(ctx: ExecutorContext, song: str = "") -> ToolResult:
    song = song.strip()
    if not song:
        return ToolResult(False, "No song given.", speak=True)
    if ctx.dry_run:
        return ToolResult(True, f"Would play {song} on YouTube.")
    try:
        video = _youtube_video_id(song)
    except Exception:  # noqa: BLE001 - fall back to a visible search
        video = None
    if video:
        webbrowser.open(f"https://www.youtube.com/watch?v={video}&autoplay=1")
        return ToolResult(True, f"Playing {song} on YouTube.")
    from urllib.parse import quote_plus

    webbrowser.open(
        "https://www.youtube.com/results?search_query="
        + quote_plus(f"{song} official audio")
    )
    return ToolResult(True, f"Opened a YouTube search for {song}.")


def _local_time(_ctx: ExecutorContext) -> ToolResult:
    now = datetime.now()
    day = now.strftime("%A, %B ") + str(now.day)
    return ToolResult(True, now.strftime("It's %I:%M %p on ") + day + ".", speak=True)


_SEARCH_UA = (
    "JenNative/0.1 (Windows desktop assistant; "
    "https://github.com/SehajveerSingh2005/jen)"
)


def _news_results(query: str, limit: int = 3) -> list[dict]:
    """Google News RSS is keyless and more reliable than scraping search HTML."""
    import xml.etree.ElementTree as ET

    import httpx

    response = httpx.get(
        "https://news.google.com/rss/search",
        params={"q": query, "hl": "en-US", "gl": "US", "ceid": "US:en"},
        headers={"User-Agent": _SEARCH_UA},
        timeout=10,
        follow_redirects=True,
    )
    response.raise_for_status()
    root = ET.fromstring(response.text)
    results = []
    for item in root.findall(".//item")[:limit]:
        title = unescape(item.findtext("title") or "").strip()
        snippet = windows_tools._strip_tags(item.findtext("description") or "")
        # Google repeats the headline in the description; keep the unique tail
        # (usually the outlet) instead of feeding the model the same words twice.
        if title and title in snippet:
            snippet = snippet.replace(title, "", 1).strip(" -")
        if title or snippet:
            results.append({"title": title, "snippet": snippet})
    return results


def _wiki_results(query: str, limit: int = 2) -> list[dict]:
    """Wikipedia is a reliable factual fallback for places, people and events."""
    import httpx

    headers = {"User-Agent": _SEARCH_UA}
    found = httpx.get(
        "https://en.wikipedia.org/w/api.php",
        params={
            "action": "query", "list": "search", "srsearch": query,
            "format": "json", "srlimit": limit,
        },
        headers=headers,
        timeout=10,
    )
    found.raise_for_status()
    results = []
    for item in found.json().get("query", {}).get("search", [])[:limit]:
        title = item.get("title", "")
        summary = httpx.get(
            "https://en.wikipedia.org/api/rest_v1/page/summary/" + title.replace(" ", "_"),
            headers=headers,
            timeout=10,
        )
        if summary.status_code != 200:
            continue
        extract = (summary.json().get("extract") or "").strip()
        if extract:
            results.append({"title": title, "snippet": extract})
    return results


def _web_search(ctx: ExecutorContext, query: str = "") -> ToolResult:
    query = query.strip()
    if not query:
        return ToolResult(False, "Nothing to search for.", speak=True)
    if ctx.dry_run:
        return ToolResult(True, f"Would search the web for {query}.")

    rows: list[dict] = []
    errors: list[str] = []
    for provider in (_news_results, _wiki_results):
        try:
            rows.extend(provider(query))
        except Exception as exc:  # noqa: BLE001 - try the next provider
            errors.append(type(exc).__name__)
        # Keep one news result and one reference result; more is prompt noise.
        if len(rows) >= 4:
            break
    if not rows:
        # Last resort: the beta's DuckDuckGo seam (works where not challenged).
        try:
            rows.extend(windows_tools._fetch_search_results(query, limit=4))
        except Exception as exc:  # noqa: BLE001
            errors.append(type(exc).__name__)

    seen: set[str] = set()
    unique = []
    for row in rows:
        title = (row.get("title") or "").strip()
        if title and title not in seen:
            seen.add(title)
            unique.append(row)
    if not unique:
        return ToolResult(False, "I couldn't find anything for that.", speak=True)
    lines = [
        f"- {row['title']}" + (f": {row['snippet']}" if row.get("snippet") else "")
        for row in unique[:5]
    ]
    return ToolResult(
        True,
        f"Web results for {query}:\n" + "\n".join(lines),
        needs_llm=True,
    )


_PLACE_ALIASES = {
    "chd": "Chandigarh",
    "nyc": "New York",
    "sf": "San Francisco",
    "la": "Los Angeles",
    "dc": "Washington",
    "uk": "United Kingdom",
    "uae": "United Arab Emirates",
}


def _geocode(location: str) -> dict:
    import httpx

    location = _PLACE_ALIASES.get(location.strip().lower(), location)
    response = httpx.get(
        "https://geocoding-api.open-meteo.com/v1/search",
        params={"name": location, "count": 1, "language": "en", "format": "json"},
        timeout=10,
    )
    response.raise_for_status()
    results = response.json().get("results") or []
    if not results:
        raise RuntimeError(f"Unknown place: {location}")
    return results[0]


def _weather(ctx: ExecutorContext, location: str = "") -> ToolResult:
    if ctx.dry_run:
        target = f" for {location}" if location else ""
        return ToolResult(True, f"Would fetch the weather{target}.")
    try:
        if location:
            place = _geocode(location)
            import httpx

            response = httpx.get(
                "https://api.open-meteo.com/v1/forecast",
                params={
                    "latitude": place["latitude"],
                    "longitude": place["longitude"],
                    "current": "temperature_2m,weather_code,wind_speed_10m,relative_humidity_2m",
                    "temperature_unit": "celsius",
                    "windspeed_unit": "kmh",
                },
                timeout=10,
            )
            response.raise_for_status()
            current = response.json()["current"]
            name = place.get("name", location)
            region = place.get("country", "")
        else:
            w = windows_tools._fetch_weather_data()
            return ToolResult(
                True,
                f"In {w['city']}, it's {w['temp']} degrees Celsius and {w['condition']}. "
                f"Humidity is {w['humidity']} percent with wind at {w['wind']} kilometers per hour.",
                speak=True,
            )
    except Exception:  # noqa: BLE001
        return ToolResult(False, "I couldn't get the weather for that place right now.", speak=True)
    condition = windows_tools._WMO_CONDITIONS.get(current["weather_code"], "unknown")
    where = f"{name}, {region}" if region else name
    message = (
        f"In {where}, it's {round(current['temperature_2m'])} degrees Celsius and {condition}. "
        f"Humidity is {current['relative_humidity_2m']} percent with wind at "
        f"{round(current['wind_speed_10m'])} kilometers per hour."
    )
    return ToolResult(True, message, speak=True)


def _delegate(name: str) -> Callable[..., ToolResult]:
    def run(ctx: ExecutorContext, **args) -> ToolResult:
        return windows_tools.execute(ctx, name, args)
    return run


def _parameters(name: str) -> dict:
    return _LEGACY[name].parameters


def _cap(
    name: str,
    title: str,
    summary: str,
    category: Category,
    risk: Risk,
    *,
    parameters: dict | None = None,
    executor: Callable[..., ToolResult] | None = None,
    ready: bool = True,
    requires_focus: bool = False,
    note: str = "",
) -> Capability:
    return Capability(
        name=name,
        title=title,
        summary=summary,
        category=category,
        risk=risk,
        parameters=parameters if parameters is not None else _parameters(name),
        executor=executor if executor is not None else _delegate(name),
        ready=ready,
        requires_focus=requires_focus,
        note=note,
    )


CATALOG: tuple[Capability, ...] = (
    _cap(
        "open_app", "Open an app",
        "Open a known Windows application by name. Use for 'open/launch/start Chrome, Notepad, Calculator, Settings, Spotify, VS Code'.",
        Category.APPS, Risk.ACTIVE,
        parameters=_obj({"app": _str("Application name")}, ["app"]),
        executor=_open_app,
    ),
    _cap(
        "google_search", "Google search",
        "Open Google search results in the browser for the user to read. Use only when they want to see results themselves ('google it').",
        Category.APPS, Risk.SAFE,
    ),
    _cap(
        "play_music", "Play music",
        "Play a named song, artist, album or playlist on YouTube in the default browser. Use only when the user names what to play; use media_control for pause/resume/next.",
        Category.MEDIA, Risk.ACTIVE,
        executor=_play_music,
    ),
    _cap(
        "media_control", "Media control",
        "Pause, resume, stop, next or previous for media already playing. Never use play_music for these.",
        Category.MEDIA, Risk.ACTIVE,
        parameters=_obj({"action": _str("Playback action", ["play", "pause", "resume", "next", "prev", "stop", "toggle"])}, ["action"]),
        executor=media_control,
    ),
    _cap(
        "volume_control", "Volume",
        "Adjust system volume: up, down, mute, unmute.",
        Category.SYSTEM, Risk.ACTIVE,
    ),
    _cap(
        "brightness_control", "Brightness",
        "Change screen brightness: up or down.",
        Category.SYSTEM, Risk.ACTIVE,
    ),
    _cap(
        "window_control", "Window control",
        "Focus, minimize, maximize or close a window. Name the app when given; otherwise the active window.",
        Category.SYSTEM, Risk.ACTIVE,
    ),
    _cap(
        "screenshot", "Screenshot",
        "Take a screenshot of the screen.",
        Category.SYSTEM, Risk.ACTIVE,
    ),
    _cap(
        "clipboard", "Clipboard",
        "Copy, paste or cut in the foreground application. Jen hides its dashboard first.",
        Category.KEYBOARD, Risk.ACTIVE, requires_focus=True,
    ),
    _cap(
        "keyboard_shortcut", "Keyboard shortcut",
        "Press a common shortcut such as undo, redo, save, new tab, close tab, refresh, find, zoom or show desktop.",
        Category.KEYBOARD, Risk.ACTIVE, requires_focus=True,
    ),
    _cap(
        "dictate", "Dictate",
        "Type text the user explicitly wants inserted into the foreground application, such as 'type hello world'. Do not use to compose an answer, poem or explanation.",
        Category.KEYBOARD, Risk.ACTIVE, requires_focus=True,
    ),
    _cap(
        "press_key", "Press a key",
        "Press one key: enter, space, tab, escape, backspace, delete or an arrow.",
        Category.KEYBOARD, Risk.ACTIVE, requires_focus=True,
    ),
    _cap(
        "local_time", "Local time",
        "Get the current local time and date.",
        Category.INFO, Risk.SAFE,
        parameters=_obj(),
        executor=_local_time,
        note="Also answered by the deterministic shortcut path.",
    ),
    _cap(
        "weather", "Weather",
        "Current weather for the user's area or a named city. Pass the city when the user names one.",
        Category.INFO, Risk.SAFE,
        parameters=_obj({"location": _str("Optional city or place; omit for the user's area")}),
        executor=_weather,
    ),
    _cap(
        "web_search", "Web lookup",
        "Look up current, live or time-sensitive information: news, sports, prices, travel, places, events or changing facts. Never use for definitions, explanations, math, coding or stable general knowledge.",
        Category.INFO, Risk.SAFE,
        executor=_web_search,
    ),
    _cap(
        "remember_fact", "Remember a fact",
        "Store a durable fact about the user only when they explicitly ask to remember it.",
        Category.MEMORY, Risk.SAFE,
    ),
    _cap(
        "power_control", "Power",
        "Lock, sleep, hibernate, restart or shut down the PC. Sensitive and blocked unless explicitly enabled.",
        Category.POWER, Risk.SENSITIVE,
        note="Set JEN_ALLOW_POWER=1 to expose it; a persisted settings toggle is still pending.",
    ),
)

_BY_NAME = {cap.name: cap for cap in CATALOG}


def by_name(name: str) -> Capability | None:
    return _BY_NAME.get(name)


def power_enabled() -> bool:
    """Sensitive actions are opt-in until a persisted settings toggle exists."""
    return os.environ.get("JEN_ALLOW_POWER") == "1"


def schemas(*, allow_sensitive: bool | None = None) -> list[dict]:
    """Schemas the model may see, filtered by readiness and risk."""
    allow = power_enabled() if allow_sensitive is None else allow_sensitive
    return [
        cap.schema() for cap in CATALOG
        if cap.ready and (allow or cap.risk is not Risk.SENSITIVE)
    ]


def _validate(cap: Capability, args: dict) -> tuple[dict, str | None]:
    schema = cap.parameters
    allowed = set(schema.get("properties", {}))
    clean = {key: value for key, value in args.items() if key in allowed}
    for key in schema.get("required", []):
        if key not in clean:
            return clean, f"{cap.title} needs '{key}'."
    for key, value in clean.items():
        rule = schema["properties"][key]
        expected = rule.get("type")
        if expected == "string" and not isinstance(value, str):
            return clean, f"{cap.title} expected text for '{key}'."
        if "enum" in rule and value not in rule["enum"]:
            return clean, f"{cap.title} does not support '{value}'."
    return clean, None


def execute(
    ctx: ExecutorContext,
    name: str,
    arguments: dict | None,
    *,
    allow_sensitive: bool | None = None,
) -> ToolResult:
    """Run one capability. Never raises; all failures become spoken results."""
    cap = _BY_NAME.get(name)
    if cap is None or not cap.ready:
        return ToolResult(False, "That action isn't available in this native build.", speak=True)
    allow = power_enabled() if allow_sensitive is None else allow_sensitive
    if cap.risk is Risk.SENSITIVE and not allow:
        return ToolResult(
            False,
            "Power commands are blocked by sensitive protection.",
            speak=True,
        )
    if not isinstance(arguments, dict):
        return ToolResult(False, "The action had invalid arguments.", speak=True)
    clean, error = _validate(cap, arguments)
    if error:
        return ToolResult(False, error, speak=True)
    if cap.requires_focus and not ctx.dry_run:
        # The dashboard owns focus when Talk was clicked; hide it before the
        # keystroke lands so the command reaches the user's previous app.
        ctx.emit({"status": "hide"})
        time.sleep(0.25)
    try:
        return cap.executor(ctx, **clean)
    except Exception:  # noqa: BLE001 - a tool must never crash a turn
        return ToolResult(False, f"Something went wrong running {cap.title.lower()}.", speak=True)


def describe() -> list[tuple[Category, list[Capability]]]:
    """Stable catalog for docs, diagnostics and tests."""
    grouped: dict[Category, list[Capability]] = {}
    for cap in CATALOG:
        grouped.setdefault(cap.category, []).append(cap)
    return list(grouped.items())


if __name__ == "__main__":
    for category, caps in describe():
        print(f"{category.value}:")
        for cap in caps:
            state = "ready" if cap.ready else "off"
            print(f"  {cap.name:18} {state:5} {cap.risk.value:9} {cap.title}")

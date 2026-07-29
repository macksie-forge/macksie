from __future__ import annotations

import json
import os
from dataclasses import asdict, dataclass
from pathlib import Path


INTELLIGENCE_MODES = ("whisper", "local", "deep", "cloud", "roundtable")
AUTONOMY_MODES = ("advise", "assist", "work")
SAFETY_MODES = ("regular", "safe")


@dataclass
class Settings:
    intelligence: str = "local"
    autonomy: str = "assist"
    safety: str = "regular"


def data_home() -> Path:
    override = os.environ.get("DAME_HOME")
    return Path(override).expanduser() if override else Path.home() / ".local/share/dame"


def settings_path() -> Path:
    return data_home() / "settings.json"


def load_settings() -> Settings:
    try:
        raw = json.loads(settings_path().read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return Settings()

    # Settings written before Dame 0.5 used a separate allow_cloud switch and
    # defaulted to advise. Migrate those installations to Maxwell's requested
    # experience: regular local-first operation that asks before acting.
    legacy = "safety" not in raw
    settings = Settings(
        intelligence=raw.get("intelligence", "local"),
        autonomy="assist" if legacy else raw.get("autonomy", "assist"),
        safety=raw.get("safety", "regular"),
    )
    if settings.intelligence not in INTELLIGENCE_MODES:
        settings.intelligence = "local"
    if settings.autonomy not in AUTONOMY_MODES:
        settings.autonomy = "assist"
    if settings.safety not in SAFETY_MODES:
        settings.safety = "regular"
    return settings


def save_settings(settings: Settings) -> None:
    destination = settings_path()
    destination.parent.mkdir(parents=True, exist_ok=True)
    temporary = destination.with_suffix(".tmp")
    temporary.write_text(json.dumps(asdict(settings), indent=2) + "\n", encoding="utf-8")
    temporary.replace(destination)

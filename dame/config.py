from __future__ import annotations

import json
import os
from dataclasses import asdict, dataclass
from pathlib import Path


INTELLIGENCE_MODES = ("whisper", "local", "deep", "cloud", "roundtable")
AUTONOMY_MODES = ("advise", "assist", "work")


@dataclass
class Settings:
    intelligence: str = "local"
    autonomy: str = "advise"
    allow_cloud: bool = False
    spending_limit_usd: float = 0.0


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

    settings = Settings(
        intelligence=raw.get("intelligence", "local"),
        autonomy=raw.get("autonomy", "advise"),
        allow_cloud=bool(raw.get("allow_cloud", False)),
        spending_limit_usd=max(0.0, float(raw.get("spending_limit_usd", 0.0))),
    )
    if settings.intelligence not in INTELLIGENCE_MODES:
        settings.intelligence = "local"
    if settings.autonomy not in AUTONOMY_MODES:
        settings.autonomy = "advise"
    return settings


def save_settings(settings: Settings) -> None:
    destination = settings_path()
    destination.parent.mkdir(parents=True, exist_ok=True)
    temporary = destination.with_suffix(".tmp")
    temporary.write_text(json.dumps(asdict(settings), indent=2) + "\n", encoding="utf-8")
    temporary.replace(destination)

import { useCallback, useEffect, useState } from "react";

const STORAGE_KEY = "macksie.portrait.profile.v1";
const EMPTY_PROFILE = {
  displayName: "",
  headline: "",
  about: "",
  location: "",
  audience: "kin",
};

function loadProfile() {
  try {
    const saved = JSON.parse(window.localStorage.getItem(STORAGE_KEY));
    return { ...EMPTY_PROFILE, ...saved };
  } catch {
    return EMPTY_PROFILE;
  }
}

export function usePortraitProfile(identity) {
  const [profile, setProfile] = useState(loadProfile);
  const [savedAt, setSavedAt] = useState(null);

  useEffect(() => {
    if (!profile.displayName && identity?.display_name) {
      setProfile((current) => ({ ...current, displayName: identity.display_name }));
    }
  }, [identity, profile.displayName]);

  const save = useCallback((next) => {
    const normalized = {
      displayName: next.displayName.trim().slice(0, 80),
      headline: next.headline.trim().slice(0, 160),
      about: next.about.trim().slice(0, 1200),
      location: next.location.trim().slice(0, 120),
      audience: ["public", "kin", "private"].includes(next.audience) ? next.audience : "kin",
    };
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(normalized));
    setProfile(normalized);
    setSavedAt(Date.now());
  }, []);

  return { profile, save, savedAt };
}

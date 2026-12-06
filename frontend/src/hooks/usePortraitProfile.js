import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";

const STORAGE_KEY = "macksie.portrait.profile.v1";
const EMPTY_PROFILE = {
  displayName: "",
  headline: "",
  about: "",
  location: "",
  audience: "kin",
};

function toCoreProfile(profile) {
  return {
    display_name: profile.displayName,
    headline: profile.headline,
    about: profile.about,
    location: profile.location,
    audience: profile.audience,
  };
}

function fromCoreProfile(profile) {
  return {
    displayName: profile.display_name || "",
    headline: profile.headline || "",
    about: profile.about || "",
    location: profile.location || "",
    audience: profile.audience || "kin",
  };
}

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
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    coreRequest("/api/v1/pic/profile").then((saved) => {
      if (!active) return;
      const normalized = fromCoreProfile(saved);
      const hasCoreProfile = Boolean(normalized.headline || normalized.about || normalized.location || normalized.displayName !== (identity?.display_name || "") || normalized.audience !== "kin");
      if (!hasCoreProfile) {
        const localDraft = loadProfile();
        if (Object.entries(EMPTY_PROFILE).some(([key, value]) => localDraft[key] !== value)) {
          const migrated = { ...localDraft, displayName: localDraft.displayName || identity?.display_name || "" };
          coreRequest("/api/v1/pic/profile", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(toCoreProfile(migrated)) }).then(() => {
            if (active) {
              window.localStorage.setItem(STORAGE_KEY, JSON.stringify(migrated));
              setProfile(migrated);
              setSavedAt(Date.now());
            }
          }).catch((cause) => { if (active) setError(cause.message); });
          setLoading(false);
          return;
        }
      }
      setProfile(normalized);
      setLoading(false);
    }).catch((cause) => {
      if (!active) return;
      setError(cause.message);
      setLoading(false);
    });
    return () => { active = false; };
  }, [identity?.display_name]);

  useEffect(() => {
    if (!profile.displayName && identity?.display_name) {
      setProfile((current) => ({ ...current, displayName: identity.display_name }));
    }
  }, [identity, profile.displayName]);

  const save = useCallback(async (next) => {
    const normalized = {
      displayName: next.displayName.trim().slice(0, 80),
      headline: next.headline.trim().slice(0, 160),
      about: next.about.trim().slice(0, 1200),
      location: next.location.trim().slice(0, 120),
      audience: ["public", "kin", "private"].includes(next.audience) ? next.audience : "kin",
    };
    setError("");
    try {
      await coreRequest("/api/v1/pic/profile", { method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(toCoreProfile(normalized)) });
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(normalized));
      setProfile(normalized);
      setSavedAt(Date.now());
    } catch (cause) { setError(cause.message); throw cause; }
  }, []);

  return { profile, save, savedAt, error, loading };
}

import { useCallback, useEffect, useState } from "react";
import { coreRequest } from "../api/coreClient";

const ENDPOINTS = {
  health: "/api/v1/health",
  identity: "/api/v1/identity",
  device: "/api/v1/device",
  network: "/api/v1/network",
  protocol: "/api/v1/protocol/info",
  announce: "/api/v1/protocol/announce",
  mesh: "/api/v1/mesh/peers",
  trustedDevices: "/api/v1/trusted-devices",
  notifications: "/api/v1/notifications",
  messages: "/api/v1/messages",
  files: "/api/v1/files",
  kinDelivery: "/api/v1/kin/delivery-status",
  relationships: "/api/v1/kin/relationships",
  continuity: "/api/v1/continuity/status",
};

const EMPTY_DATA = Object.fromEntries(Object.keys(ENDPOINTS).map((key) => [key, null]));

async function fetchManorState() {
  const entries = await Promise.all(
    Object.entries(ENDPOINTS).map(async ([key, path]) => {
      try {
        return [key, await coreRequest(path), null];
      } catch (error) {
        return [key, null, error.message];
      }
    }),
  );

  const data = { ...EMPTY_DATA };
  const errors = {};
  for (const [key, value, error] of entries) {
    data[key] = value;
    if (error) errors[key] = error;
  }
  return { data, errors };
}

export function useManorState(refreshIntervalMs = 15000) {
  const [state, setState] = useState({ data: EMPTY_DATA, errors: {}, loading: true, refreshedAt: null });

  const refresh = useCallback(async () => {
    const next = await fetchManorState();
    setState({ ...next, loading: false, refreshedAt: Date.now() });
  }, []);

  useEffect(() => {
    refresh();
    const interval = window.setInterval(refresh, refreshIntervalMs);
    return () => window.clearInterval(interval);
  }, [refresh, refreshIntervalMs]);

  return { ...state, refresh };
}

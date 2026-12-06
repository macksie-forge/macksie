import { useCallback, useEffect, useMemo, useState } from "react";

const STORAGE_KEY = "macksie.manor.layout.v1";
export const MANOR_WIDGETS = ["activity", "network", "sentinel", "com", "chronicle", "vault", "kin"];

function normalizeLayout(value) {
  const order = Array.isArray(value?.order)
    ? value.order.filter((id, index, entries) => MANOR_WIDGETS.includes(id) && entries.indexOf(id) === index)
    : [];
  for (const id of MANOR_WIDGETS) if (!order.includes(id)) order.push(id);
  const hidden = Array.isArray(value?.hidden)
    ? value.hidden.filter((id) => MANOR_WIDGETS.includes(id))
    : [];
  return { order, hidden };
}

function loadLayout() {
  try {
    return normalizeLayout(JSON.parse(window.localStorage.getItem(STORAGE_KEY)));
  } catch {
    return normalizeLayout(null);
  }
}

export function useManorLayout() {
  const [layout, setLayout] = useState(loadLayout);

  useEffect(() => {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(layout));
  }, [layout]);

  const move = useCallback((id, direction) => {
    setLayout((current) => {
      const order = [...current.order];
      const from = order.indexOf(id);
      const to = from + direction;
      if (from < 0 || to < 0 || to >= order.length) return current;
      [order[from], order[to]] = [order[to], order[from]];
      return { ...current, order };
    });
  }, []);

  const hide = useCallback((id) => {
    setLayout((current) => current.hidden.includes(id)
      ? current
      : { ...current, hidden: [...current.hidden, id] });
  }, []);

  const show = useCallback((id) => {
    setLayout((current) => ({ ...current, hidden: current.hidden.filter((entry) => entry !== id) }));
  }, []);

  const reset = useCallback(() => setLayout(normalizeLayout(null)), []);
  const visible = useMemo(
    () => layout.order.filter((id) => !layout.hidden.includes(id)),
    [layout],
  );

  return { ...layout, visible, move, hide, show, reset };
}

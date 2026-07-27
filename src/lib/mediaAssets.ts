import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

const URI_SCHEME = /^[a-z][a-z0-9+.-]*:/i;
const PKG_PREFIX = "pkg://";

export function resolveLocalMediaPath(path: string | null | undefined): string | null {
  if (!path) return null;
  const trimmed = path.trim();
  if (!trimmed || URI_SCHEME.test(trimmed) || trimmed.startsWith("//")) {
    return null;
  }
  return trimmed.startsWith("/") ? trimmed : `/${trimmed}`;
}

// pkg://<package-id>/<relative-path> references resolve to data URLs read
// straight from the installed .ofm archive by the backend. Results (including
// misses, stored as null) are cached for the session — crests are requested by
// dozens of components at once.
const packagedMediaCache = new Map<string, string | null>();
const packagedMediaPending = new Map<string, Promise<string | null>>();

function isPackagedMedia(path: string | null | undefined): path is string {
  return typeof path === "string" && path.startsWith(PKG_PREFIX);
}

function loadPackagedMedia(path: string): Promise<string | null> {
  if (packagedMediaCache.has(path)) {
    return Promise.resolve(packagedMediaCache.get(path) ?? null);
  }
  const pending = packagedMediaPending.get(path);
  if (pending) return pending;
  const request = invoke<string | null>("read_media_asset", { path })
    .catch(() => null)
    .then((dataUrl) => {
      packagedMediaCache.set(path, dataUrl ?? null);
      packagedMediaPending.delete(path);
      return dataUrl ?? null;
    });
  packagedMediaPending.set(path, request);
  return request;
}

/// Resolve a media reference to an <img src> value: local public paths
/// synchronously, pkg:// references asynchronously (null until loaded).
export function useMediaSrc(path: string | null | undefined): string | null {
  const packaged = isPackagedMedia(path);
  const [resolved, setResolved] = useState<string | null>(() =>
    packaged ? (packagedMediaCache.get(path) ?? null) : null,
  );

  useEffect(() => {
    if (!packaged) return;
    let alive = true;
    void loadPackagedMedia(path).then((dataUrl) => {
      if (alive) setResolved(dataUrl);
    });
    return () => {
      alive = false;
    };
  }, [packaged, path]);

  if (packaged) return resolved;
  return resolveLocalMediaPath(path);
}

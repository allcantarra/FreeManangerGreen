import type { TFunction } from "i18next";

/**
 * Localized region label, falling back to a humanized form of the region id
 * (or an explicit fallback name) when no translation exists.
 */
export function buildRegionLabel(
  t: TFunction,
  regionId: string,
  fallbackName?: string,
): string {
  return t(`teamSelect.regionLabels.${regionId}`, {
    defaultValue:
      fallbackName ??
      regionId
        .split("-")
        .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
        .join(" "),
  });
}

/** Coarse confederation bucket for a country, used when no competition pins a
 * team to an authored region. */
export function inferRegionId(countryCode: string): string {
  // Data-driven packs (real-world country ids) mostly use FIFA-style
  // 3-letter codes ("BRA", "ARG") rather than ISO-2 ("BR", "AR") — check
  // both so this fallback doesn't dump every real-data country into Europe.
  switch (countryCode) {
    case "BR":
    case "BRA":
    case "AR":
    case "ARG":
    case "UY":
    case "URY":
    case "CL":
    case "CHL":
    case "CO":
    case "COL":
    case "PE":
    case "PER":
    case "EC":
    case "ECU":
    case "VE":
    case "VEN":
    case "PY":
    case "PAR":
    case "BO":
    case "BOL":
      return "south-america";
    case "US":
    case "USA":
    case "CA":
    case "CAN":
    case "MX":
    case "MEX":
      return "north-america";
    case "CR":
    case "CRC":
    case "PA":
    case "PAN":
    case "HN":
    case "HON":
    case "GT":
    case "GUA":
    case "SV":
    case "NI":
      return "central-america";
    case "AU":
    case "AUS":
    case "NZ":
    case "NZL":
      return "oceania";
    case "JP":
    case "JPN":
    case "KR":
    case "KOR":
    case "CN":
    case "CHN":
    case "SA":
    case "KSA":
    case "QA":
    case "QAT":
      return "asia";
    default:
      return "europe";
  }
}

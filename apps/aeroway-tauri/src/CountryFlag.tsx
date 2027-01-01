import type { ReactNode } from "react";

const FLAGS: Record<string, ReactNode> = {
  US: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#b22234" />
      <path d="M0 4.5h60M0 13.5h60M0 22.5h60M0 31.5h60" stroke="#fff" strokeWidth="3.2" />
      <rect width="26" height="21" fill="#3c3b6e" />
    </svg>
  ),
  CA: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <rect width="15" height="40" fill="#d52b1e" />
      <rect x="45" width="15" height="40" fill="#d52b1e" />
      <path d="M30 8l2.2 6.2 6.4-1.4-3.4 5.2 5.2 2.2-6.2 1.6.8 6.6L30 25.2l-5 3.2.8-6.6-6.2-1.6 5.2-2.2-3.4-5.2 6.4 1.4z" fill="#d52b1e" />
    </svg>
  ),
  DE: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#000" />
      <rect y="13.3" width="60" height="13.4" fill="#d00" />
      <rect y="26.7" width="60" height="13.3" fill="#ffce00" />
    </svg>
  ),
  PL: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <rect y="20" width="60" height="20" fill="#dc143c" />
    </svg>
  ),
  SE: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#006aa7" />
      <rect x="16" width="8" height="40" fill="#fecc00" />
      <rect y="16" width="60" height="8" fill="#fecc00" />
    </svg>
  ),
  FR: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="20" height="40" fill="#002395" />
      <rect x="20" width="20" height="40" fill="#fff" />
      <rect x="40" width="20" height="40" fill="#ed2939" />
    </svg>
  ),
  GB: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#012169" />
      <path d="M0 0l60 40M60 0L0 40" stroke="#fff" strokeWidth="8" />
      <path d="M0 0l60 40M60 0L0 40" stroke="#c8102e" strokeWidth="4" />
      <path d="M30 0v40M0 20h60" stroke="#fff" strokeWidth="12" />
      <path d="M30 0v40M0 20h60" stroke="#c8102e" strokeWidth="7" />
    </svg>
  ),
  LU: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#ed2939" />
      <rect y="13.3" width="60" height="13.4" fill="#fff" />
      <rect y="26.7" width="60" height="13.3" fill="#00a1de" />
    </svg>
  ),
  NL: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#ae1c28" />
      <rect y="13.3" width="60" height="13.4" fill="#fff" />
      <rect y="26.7" width="60" height="13.3" fill="#21468b" />
    </svg>
  ),
  FI: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <rect x="16" width="8" height="40" fill="#003580" />
      <rect y="16" width="60" height="8" fill="#003580" />
    </svg>
  ),
  JP: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <circle cx="30" cy="20" r="11" fill="#bc002d" />
    </svg>
  ),
  SG: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <rect width="60" height="20" fill="#ed2939" />
      <circle cx="16" cy="10" r="6" fill="#fff" />
      <circle cx="18.5" cy="10" r="5" fill="#ed2939" />
    </svg>
  ),
  CH: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#d52b1e" />
      <rect x="26" y="8" width="8" height="24" fill="#fff" />
      <rect x="18" y="16" width="24" height="8" fill="#fff" />
    </svg>
  ),
  AT: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#ed2939" />
      <rect y="13.3" width="60" height="13.4" fill="#fff" />
    </svg>
  ),
  CZ: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <rect y="20" width="60" height="20" fill="#d7141a" />
      <path d="M0 0l28 20L0 40z" fill="#11457e" />
    </svg>
  ),
  NO: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#ba0c2f" />
      <rect x="14" width="12" height="40" fill="#fff" />
      <rect y="14" width="60" height="12" fill="#fff" />
      <rect x="17" width="6" height="40" fill="#00205b" />
      <rect y="17" width="60" height="6" fill="#00205b" />
    </svg>
  ),
  DK: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#c60c30" />
      <rect x="16" width="8" height="40" fill="#fff" />
      <rect y="16" width="60" height="8" fill="#fff" />
    </svg>
  ),
  IT: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="20" height="40" fill="#009246" />
      <rect x="20" width="20" height="40" fill="#fff" />
      <rect x="40" width="20" height="40" fill="#ce2b37" />
    </svg>
  ),
  ES: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#aa151b" />
      <rect y="10" width="60" height="20" fill="#f1bf00" />
    </svg>
  ),
  BR: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#009b3a" />
      <path d="M30 6l22 14-22 14L8 20z" fill="#fedf00" />
      <circle cx="30" cy="20" r="7" fill="#002776" />
    </svg>
  ),
  AU: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#012169" />
      <rect width="28" height="20" fill="#012169" />
      <path d="M0 0l28 20M28 0L0 20" stroke="#fff" strokeWidth="3" />
      <path d="M14 0v20M0 10h28" stroke="#fff" strokeWidth="5" />
      <path d="M14 0v20M0 10h28" stroke="#c8102e" strokeWidth="2.5" />
      <circle cx="42" cy="12" r="2" fill="#fff" />
      <circle cx="48" cy="22" r="2" fill="#fff" />
      <circle cx="40" cy="28" r="2" fill="#fff" />
    </svg>
  ),
  KR: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <circle cx="30" cy="20" r="9" fill="#cd2e3a" />
      <path d="M21 20a9 9 0 0 0 18 0" fill="#0047a0" />
    </svg>
  ),
  HK: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#de2910" />
      <circle cx="30" cy="20" r="7" fill="#fff" />
    </svg>
  ),
  TR: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#e30a17" />
      <circle cx="24" cy="20" r="9" fill="#fff" />
      <circle cx="27.5" cy="20" r="7.2" fill="#e30a17" />
      <path d="M36 20l2.2 1.6-.8-2.6 2.2-1.6h-2.7L36 14.8l-.9 2.6h-2.7l2.2 1.6-.8 2.6z" fill="#fff" />
    </svg>
  ),
  RU: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#fff" />
      <rect y="13.3" width="60" height="13.4" fill="#0039a6" />
      <rect y="26.7" width="60" height="13.3" fill="#d52b1e" />
    </svg>
  ),
  UA: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#0057b7" />
      <rect y="20" width="60" height="20" fill="#ffd700" />
    </svg>
  ),
  KZ: (
    <svg viewBox="0 0 60 40" aria-hidden="true">
      <rect width="60" height="40" fill="#00afca" />
      <circle cx="32" cy="18" r="7" fill="#fec50c" />
      <path d="M32 8l1.4 4.2h4.4l-3.6 2.6 1.4 4.2-3.6-2.6-3.6 2.6 1.4-4.2-3.6-2.6h4.4z" fill="#fec50c" />
    </svg>
  ),
};

export function normalizeCountryCode(code: string): string {
  const upper = code.trim().toUpperCase();
  return upper === "UK" ? "GB" : upper;
}

export function CountryFlag({ code }: { code: string }) {
  const normalized = normalizeCountryCode(code);
  const flag = FLAGS[normalized];
  return (
    <span className="country-flag" title={normalized} aria-label={normalized}>
      {flag ?? (
        <svg viewBox="0 0 60 40" aria-hidden="true">
          <rect width="60" height="40" rx="3" fill="#12355b" />
          <text x="30" y="26" textAnchor="middle" fill="#f8fafc" fontSize="16" fontFamily="Segoe UI, sans-serif">
            {normalized.slice(0, 2) || "?"}
          </text>
        </svg>
      )}
    </span>
  );
}

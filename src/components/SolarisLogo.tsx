import React from "react";

interface SolarisLogoProps {
  size?: number;
  className?: string;
}

/**
 * Original SOLARIS geometric solar aperture mark.
 */
export const SolarisLogo: React.FC<SolarisLogoProps> = ({ size = 24, className }) => (
  <svg
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 64 64"
    width={size}
    height={size}
    className={className}
    aria-label="SOLARIS"
  >
    <rect
      x="3"
      y="3"
      width="58"
      height="58"
      rx="14"
      fill="#111419"
      stroke="currentColor"
      strokeOpacity="0.18"
      strokeWidth="1.5"
    />
    <g fill="none" stroke="var(--accent)" strokeWidth="4" strokeLinecap="round">
      <path d="M 32 12 A 20 20 0 0 1 49.3 22" />
      <path d="M 49.3 42 A 20 20 0 0 1 22 49.3" />
      <path d="M 12.7 37 A 20 20 0 0 1 22 14.7" />
      <path d="M 32 19 A 13 13 0 0 1 44.5 29" strokeWidth="3.5" />
      <path d="M 41 41 A 13 13 0 0 1 19 32" strokeWidth="3.5" />
      <path d="M 21.5 24 A 13 13 0 0 1 28 19.6" strokeWidth="3.5" />
    </g>
    <circle cx="32" cy="32" r="5" fill="var(--accent)" />
  </svg>
);

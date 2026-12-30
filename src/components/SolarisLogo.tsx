import React from "react";

interface SolarisLogoProps {
  size?: number;
  className?: string;
}

/**
 * Canonical SOLARIS emblem (generated from scripts/generate_brand_assets.py).
 * Identical across desktop app UI, Windows icon, documentation, and GitHub social preview.
 */
export const SolarisLogo: React.FC<SolarisLogoProps> = ({ size = 24, className }) => (
  <svg
    xmlns="http://www.w3.org/2000/svg"
    viewBox="0 0 512 512"
    width={size}
    height={size}
    className={className}
    aria-label="SOLARIS"
  >
    <rect
      x="16"
      y="16"
      width="480"
      height="480"
      rx="112"
      ry="112"
      fill="#111419"
      stroke="#2A303D"
      strokeWidth="10"
    />
      <path d="M 256.00 82.00 A 174.00 174.00 0 0 1 429.89 262.07 L 389.92 260.68 A 134.00 134.00 0 0 0 256.00 122.00 Z" fill="var(--accent)"/>
      <path d="M 406.69 343.00 A 174.00 174.00 0 0 1 163.79 403.56 L 184.99 369.64 A 134.00 134.00 0 0 0 372.05 323.00 Z" fill="var(--accent)"/>
      <path d="M 105.31 343.00 A 174.00 174.00 0 0 1 174.31 102.37 L 193.09 137.69 A 134.00 134.00 0 0 0 139.95 323.00 Z" fill="var(--accent)"/>
      <path d="M 302.37 151.86 A 114.00 114.00 0 0 1 358.46 305.97 L 327.90 291.07 A 80.00 80.00 0 0 0 288.54 182.92 Z" fill="var(--accent)"/>
      <path d="M 323.01 348.23 A 114.00 114.00 0 0 1 161.49 319.75 L 189.68 300.74 A 80.00 80.00 0 0 0 303.02 320.72 Z" fill="var(--accent)"/>
      <path d="M 142.62 267.92 A 114.00 114.00 0 0 1 248.05 142.28 L 250.42 176.19 A 80.00 80.00 0 0 0 176.44 264.36 Z" fill="var(--accent)"/>
      <circle cx="256" cy="256" r="50" fill="var(--accent)"/>
  </svg>
);

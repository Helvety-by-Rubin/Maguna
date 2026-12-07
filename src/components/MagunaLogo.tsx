interface MagunaLogoProps {
  className?: string;
}

export function MagunaLogo({ className = "h-7 w-7" }: MagunaLogoProps) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 512 512"
      fill="none"
      className={className}
      aria-label="Maguna"
    >
      <defs>
        <linearGradient
          id="maguna-bg"
          x1="64"
          y1="32"
          x2="448"
          y2="480"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stopColor="#1C1C20" />
          <stop offset="100%" stopColor="#0E0E11" />
        </linearGradient>
        <linearGradient
          id="maguna-stroke"
          x1="256"
          y1="20"
          x2="256"
          y2="492"
          gradientUnits="userSpaceOnUse"
        >
          <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.16" />
          <stop offset="100%" stopColor="#FFFFFF" stopOpacity="0.03" />
        </linearGradient>
      </defs>
      <rect x="20" y="20" width="472" height="472" rx="112" fill="url(#maguna-bg)" />
      <rect
        x="24"
        y="24"
        width="464"
        height="464"
        rx="108"
        stroke="url(#maguna-stroke)"
        strokeWidth="8"
      />
      <path
        d="M126 364V156C126 149.373 131.373 144 138 144H172.5C176.286 144 179.852 145.786 182.12 148.818L256 247.6L329.88 148.818C332.148 145.786 335.714 144 339.5 144H374C380.627 144 386 149.373 386 156V364C386 370.627 380.627 376 374 376H342C335.373 376 330 370.627 330 364V234.5L268.2 315.4C262.1 323.4 249.9 323.4 243.8 315.4L182 234.5V364C182 370.627 176.627 376 170 376H138C131.373 376 126 370.627 126 364Z"
        fill="#F7F7F8"
      />
      <rect x="240" y="346" width="32" height="32" rx="8" fill="#E11D48" />
    </svg>
  );
}

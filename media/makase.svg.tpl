<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512">
  <title>Makase</title>
  <desc>Makase's m mark in the theme's colors, with a hard shadow.</desc>
  <defs>
    <linearGradient id="main" x1="0" y1="0" x2="1" y2="1">
      <stop stop-color="{{ icon_main }}"/>
      <stop offset="1" stop-color="{{ icon_main_end }}"/>
    </linearGradient>
  </defs>
  <g transform="translate(256 256) scale(1.08) translate(-256 -256)">
    <rect x="48" y="60" width="416" height="416" rx="108" fill="{{ icon_shadow }}"/>
    <rect x="48" y="48" width="416" height="416" rx="108" fill="url(#main)"/>
    <g transform="translate(48 48) scale(3.4667)" fill="none" stroke="{{ icon_paper }}" stroke-width="9.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M32 31V60"/>
      <path d="M32 44A13.5 13.5 0 0 1 59 44V60"/>
      <path d="M59 44A13.5 13.5 0 0 1 86 44V69A11 11 0 0 1 75 80H37"/>
      <path d="M46.5 70L36.5 80L46.5 90"/>
    </g>
  </g>
</svg>

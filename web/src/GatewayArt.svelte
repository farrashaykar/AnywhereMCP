<!-- Isometric gateway. Every port and trace shares the same 2:1 grid. -->
<svg viewBox="0 0 336 160" fill="none" aria-hidden="true">
  <defs>
    <pattern id="dots" width="12" height="12" patternUnits="userSpaceOnUse">
      <circle cx="1" cy="1" r="0.85" fill="currentColor" opacity=".24" />
    </pattern>
  </defs>
  <rect width="336" height="160" fill="url(#dots)" />
  <g stroke="currentColor" opacity=".53" stroke-linejoin="round">
    <path
      d="M10 115 104 68 68 50 98 35M30 142l128-64m-112 69 108-54m88-85-104 52M336 32l-96 48 50 25 46-23M336 64l-48 24 48 24M306 149l-86-43"
    />
    <circle cx="10" cy="115" r="3" /><circle cx="306" cy="149" r="3" /><circle
      cx="98"
      cy="35"
      r="3"
    />
  </g>
  <path d="M92 135 194 84 260 117 200 147H116Z" fill="currentColor" opacity=".09" />
  {#each [2, 1, 0] as layer}
    <g
      transform={'translate(0 ' + layer * 21 + ')'}
      stroke="#182823"
      stroke-width="1.3"
      stroke-linejoin="round"
    >
      <path d="m112 55 68-34 68 34v15l-68 34-68-34Z" fill={layer === 1 ? '#ee622c' : '#35463e'} />
      <path d="m112 55 68 34v15l-68-34Z" fill={layer === 1 ? '#ff9152' : '#bbc9bc'} />
      <path d="m112 55 68-34 68 34-68 34Z" fill={layer === 1 ? '#f98548' : '#f4f4e9'} />
      <path d="m119 65 6 3m4 2 6 3m4 2 6 3" stroke-width="2" />
      <path d="m212 80 19-9" stroke={layer === 1 ? '#452c1e' : '#e7efdf'} />
      <circle cx="238" cy="68" r="2" fill="#f8df77" stroke="none" />
    </g>
  {/each}
  <path d="m150 56 38-11 6 5-39 11zm15 8 26-7 14 7-6 4-10-5-17 5z" fill="#283831" />
  <g fill="#fe7a35" stroke="#35291f" stroke-width="1">
    <circle cx="30" cy="142" r="4" /><circle cx="290" cy="105" r="4" /><circle
      cx="242"
      cy="8"
      r="4"
    />
  </g>
</svg>

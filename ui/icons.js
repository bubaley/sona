/* exported icons, icon */
const paths = {
  insert:'<path d="M5 19 19 5M6 5h13v13" stroke-width="2.2"/>',
  cursor:'<path d="m4 3 6 17 2.4-7.5L20 10z"/>',
  pin:'<circle cx="12" cy="10" r="2.4"/><path d="M19 10c0 5-7 11-7 11S5 15 5 10a7 7 0 0 1 14 0Z"/>',
  power:'<path d="M12 3v9m-5.8-6a9 9 0 1 0 11.6 0"/>',
  tray:'<rect x="2" y="4" width="20" height="16" rx="4"/><path d="M2 10h20M6 7h1m3 0h1"/>',
  minimize:'<path d="M5 12h14"/>',
  maximize:'<path d="M5 11V5h6m2 14h6v-6M5 5l14 14"/>',
  restore:'<path d="M11 5v6H5m14 2h-6v6M4 4l7 7m2 2 7 7"/>',
  keyboard:'<rect x="2" y="5" width="20" height="14" rx="3"/><path d="M6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M8 15h8"/>',
  pencil:'<path d="m15 5 4 4M4 20l5-1L21 7a2 2 0 0 0 0-3l-1-1a2 2 0 0 0-3 0L5 15z"/>',
  brand:'<g fill="currentColor" stroke="none" transform="translate(12 12) skewX(-11) scale(.88)"><rect x="-11.6" y="-3" width="3.2" height="6" rx="1.6"/><rect x="-6.6" y="-8" width="3.2" height="16" rx="1.6"/><rect x="-1.6" y="-11.5" width="3.2" height="23" rx="1.6"/><rect x="3.4" y="-6.5" width="3.2" height="13" rx="1.6"/><rect x="8.4" y="-3" width="3.2" height="6" rx="1.6"/></g>',
  mic:'<rect x="8.5" y="2" width="7" height="13" rx="3.5"/><path d="M5 10.5v1a7 7 0 0 0 14 0v-1M12 19v3"/>',
  gear:'<path d="m9.5 3 .6-1h3.8l1 2.8 2 .9 2.8-1 2 3.5-2 2.2v3.2l2 2.2-2 3.5-2.8-1-2 .9-1 2.8h-3.8l-1-2.8-2-.9-2.8 1-2-3.5 2-2.2v-3.2l-2-2.2 2-3.5 2.8 1 2-.9z"/><circle cx="12" cy="12" r="3.5"/>',
  down:'<path d="m6 9 6 6 6-6"/>',
  globe:'<circle cx="12" cy="12" r="9.5"/><ellipse cx="12" cy="12" rx="4.3" ry="9.5"/><path d="M3 12h18"/>',
  import:'<path d="M12 16V3m-5 5 5-5 5 5M3 14v4a3 3 0 0 0 3 3h12a3 3 0 0 0 3-3v-4"/>',
  plus:'<path d="M5 12h14M12 5v14"/>',
  audio:'<path stroke-width="2.1" d="M2 10v4m4-8v12m4-16v20m4-15v10m4-12v14m4-9v4"/>',
  search:'<circle cx="10.5" cy="10.5" r="7"/><path d="m16 16 5 5"/>',
  filter:'<path d="M3 8h4m4 0h10M3 16h10m4 0h4"/><circle cx="9" cy="8" r="2"/><circle cx="15" cy="16" r="2"/>',
  lock:'<rect x="5" y="10" width="14" height="11" rx="3"/><path d="M8 10V7a4 4 0 0 1 8 0v3M12 14v3"/>',
  chip:'<rect x="5" y="5" width="14" height="14" rx="3"/><path d="M9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3"/><rect x="9" y="9" width="6" height="6" rx="1"/>',
  copy:'<rect x="8" y="8" width="13" height="13" rx="3"/><path d="M16 5a2 2 0 0 0-2-2H6a3 3 0 0 0-3 3v8a2 2 0 0 0 2 2"/>',
  trash:'<path d="M3 6h18M9 6V3h6v3m-9 0 1 13q0 2 2 2h6q2 0 2-2l1-13M10 10v7m4-7v7"/>',
  retry:'<path d="M4 5v6h6M4 11a8 8 0 1 1 2 7"/>',
  check:'<path d="m4 12 5 5L20 6"/>',
  close:'<path d="M5 5l14 14m0-14L5 19"/>',
  play:'<path fill="currentColor" d="m7 4 13 8-13 8z"/>',
  pause:'<path stroke-width="4" d="M8 5v14M16 5v14"/>',
  stop:'<rect x="5" y="5" width="14" height="14" rx="3" fill="currentColor"/>'
};
function icon(el,name) {
  el.innerHTML='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">'+paths[name]+'</svg>';
}
function icons(root) {
  root.querySelectorAll('[data-icon]').forEach(el=>icon(el,el.dataset.icon));
  root.querySelectorAll('button[title]').forEach(el=>el.setAttribute('aria-label',el.title));
}

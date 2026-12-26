// Colourblind mode on a website: every colour on the page is shifted so that reds and greens
// that look alike differ in brightness and blue. Run again with `false` to take it off.
// No innerHTML and no style sheet, so that a page's own rules (CSP, Trusted Types) allow it.
(function (on) {
  const id = 'featherfall-colours', root = document.documentElement;
  if (!root) return;
  const had = document.getElementById(id + '-svg');
  if (!on) {
    if (had) { had.remove(); root.style.removeProperty('filter'); }
    return;
  }
  if (!had) {
    const make = (name, attributes) => {
      const el = document.createElementNS('http://www.w3.org/2000/svg', name);
      for (const key in attributes) el.setAttribute(key, attributes[key]);
      return el;
    };
    const svg = make('svg', { id: id + '-svg', width: '0', height: '0', 'aria-hidden': 'true' });
    svg.style.position = 'absolute';
    const filter = make('filter', { id, 'color-interpolation-filters': 'sRGB' });
    filter.appendChild(make('feColorMatrix', { type: 'matrix', values: '1 0 0 0 0 .163 .724 .113 0 0 .455 -.646 1.191 0 0 0 0 0 1 0' }));
    svg.appendChild(filter);
    root.appendChild(svg);
  }
  // A page with a <base> would look for "#id" at that other address.
  const at = document.querySelector('base[href]') ? location.href.split('#')[0] : '';
  root.style.setProperty('filter', 'url("' + at + '#' + id + '")', 'important');
})

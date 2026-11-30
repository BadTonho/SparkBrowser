// The "Medallion" clock style: an analog dial whose outer ring (teeth and the four day-period medallions) makes
// one turn every 24 hours, so the current period is the one closest to the top, and it is the one lit up.
// Drawn with SVG presentation attributes only: the page's CSP rejects inline styles.
(() => {
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const TEETH = 24;
  const MEDALLION_ORBIT = 126;
  const ARC_RADIUS = 74;

  const dials = new WeakMap();

  const turn = degrees => ((degrees % 360) + 360) % 360;

  // Clockwise degrees from 12 o'clock. The ring turns backwards so that the next period arrives from the right.
  function angles(now, showSeconds) {
    const hours = now.getHours();
    const minutes = now.getMinutes();
    const seconds = now.getSeconds();
    return {
      ring: turn(-(hours + minutes / 60 - 12) * 15),
      hour: (hours % 12) * 30 + minutes * 0.5,
      minute: minutes * 6 + (showSeconds ? seconds * 0.1 : 0),
      second: seconds * 6,
    };
  }

  // The light arc inside the ring, running clockwise from the hour hand to the minute hand.
  function arcPath(from, to) {
    const sweep = turn(to - from);
    if (sweep < 1) return '';
    const point = degrees => {
      const radians = (degrees * Math.PI) / 180;
      return `${(ARC_RADIUS * Math.sin(radians)).toFixed(2)} ${(-ARC_RADIUS * Math.cos(radians)).toFixed(2)}`;
    };
    return `M ${point(from)} A ${ARC_RADIUS} ${ARC_RADIUS} 0 ${sweep > 180 ? 1 : 0} 1 ${point(to)}`;
  }

  function node(parent, tag, attributes = {}) {
    const element = document.createElementNS(SVG_NS, tag);
    for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, String(value));
    parent.appendChild(element);
    return element;
  }

  const circle = (parent, cx, cy, r, fill, extra = {}) => node(parent, 'circle', { cx, cy, r, fill, ...extra });
  const path = (parent, d, fill, extra = {}) => node(parent, 'path', { d, fill, ...extra });

  // Medallion artwork, drawn in a 24-unit radius around (0, 0). Listed clockwise from the top of the ring.
  const PERIODS = [
    { name: 'day', angle: 0, paint(group) {
      circle(group, 0, 0, 24, '#6f8391');
      circle(group, 0, -1, 15, '#f4f1e4', { opacity: 0.28 });
      circle(group, 0, -1, 10.5, '#f6f3e8');
    } },
    { name: 'sunset', angle: 90, paint(group) {
      circle(group, 0, 0, 24, '#6b3d5c');
      path(group, 'M -23.5 -5 H 23.5 A 24 24 0 0 1 22.6 8 H -22.6 A 24 24 0 0 1 -23.5 -5 Z', '#b4533f');
      path(group, 'M -11 6 A 11 11 0 0 1 11 6 Z', '#f6bd4a');
      path(group, 'M -23.2 6 H 23.2 A 24 24 0 0 1 -23.2 6 Z', '#2e2a45');
      path(group, 'M -12 11 H 12 M -7 16 H 7', 'none', { stroke: '#e79a45', 'stroke-width': 1.6, 'stroke-linecap': 'round' });
    } },
    { name: 'night', angle: 180, paint(group) {
      circle(group, 0, 0, 24, '#14203c');
      path(group, 'M 3 -14 A 14 14 0 1 0 14 8 A 11.5 11.5 0 0 1 3 -14 Z', '#e9edf5');
      for (const [x, y, r] of [[11, -9, 1.5], [15, 1, 1], [-14, -11, 1], [-3, 17, 0.9]]) circle(group, x, y, r, '#f4f6fb');
    } },
    { name: 'dawn', angle: 270, paint(group) {
      circle(group, 0, 0, 24, '#46535f');
      circle(group, 7, -5, 8, '#e8d9ac');
      for (const [x, y, r] of [[-9, 6, 7], [0, 1, 9], [10, 7, 6.5]]) circle(group, x, y, r, '#c3cad1');
      path(group, 'M -13 6 H 13 V 13.5 H -13 Z', '#c3cad1');
    } },
  ];

  function build(host) {
    const svg = document.createElementNS(SVG_NS, 'svg');
    for (const [name, value] of [['class', 'clock-dial-art'], ['viewBox', '-160 -160 320 320'], ['aria-hidden', 'true'], ['focusable', 'false']]) {
      svg.setAttribute(name, value);
    }

    circle(svg, 0, 0, 86, '#07090c', { opacity: 0.8 });

    const ring = node(svg, 'g', { class: 'clock-dial-ring' });
    circle(ring, 0, 0, 90, 'none', { stroke: '#2b2720', 'stroke-width': 9 });
    circle(ring, 0, 0, 94.5, 'none', { stroke: '#8d8069', 'stroke-width': 1 });
    circle(ring, 0, 0, 85.5, 'none', { stroke: '#6d6351', 'stroke-width': 1 });
    for (let index = 0; index < TEETH; index++) {
      const tooth = node(ring, 'g', { transform: `rotate(${(360 / TEETH) * index})` });
      path(tooth, 'M -6 -94 L 0 -104 L 6 -94 Z', '#4a4337', { stroke: '#8d8069', 'stroke-width': 1 });
      circle(tooth, 0, -90, 1.7, '#a89a7e');
    }

    const medallions = PERIODS.map(period => {
      const medallion = node(ring, 'g', { class: `clock-dial-medallion clock-dial-${period.name}` });
      const frame = circle(medallion, 0, 0, 29, '#17140f');
      period.paint(medallion);
      circle(medallion, 0, 0, 24, 'none', { stroke: '#0b0a08', 'stroke-width': 2 });
      return { element: medallion, frame, angle: period.angle };
    });

    const arc = path(svg, '', 'none', { class: 'clock-dial-arc', stroke: '#f2f2ee', 'stroke-width': 3, 'stroke-linecap': 'round', opacity: 0.85 });
    const hour = node(svg, 'g', { class: 'clock-dial-hour' });
    path(hour, 'M -2.6 8 L -3.6 -30 L 0 -46 L 3.6 -30 L 2.6 8 Z', '#cfc9bc', { stroke: '#0b0a08', 'stroke-width': 0.8 });
    const minute = node(svg, 'g', { class: 'clock-dial-minute' });
    path(minute, 'M -2 8 L -3 -46 L 0 -72 L 3 -46 L 2 8 Z', '#f6f4ee', { stroke: '#0b0a08', 'stroke-width': 0.8 });
    const second = node(svg, 'g', { class: 'clock-dial-second' });
    path(second, 'M 0 14 V -76', 'none', { stroke: '#d9a441', 'stroke-width': 1.4, 'stroke-linecap': 'round' });
    circle(svg, 0, 0, 9.5, '#12100c', { stroke: '#d8d2c4', 'stroke-width': 3.4 });
    circle(svg, 0, 0, 2.2, '#d8d2c4');

    host.appendChild(svg);
    return { ring, medallions, arc, hour, minute, second };
  }

  function render(host, { now, showSeconds, label }) {
    let dial = dials.get(host);
    if (!dial) {
      dial = build(host);
      dials.set(host, dial);
    }
    const at = angles(now, showSeconds);
    dial.ring.setAttribute('transform', `rotate(${at.ring})`);
    for (const { element, frame, angle } of dial.medallions) {
      // Each period covers the quarter turn centered on the top.
      const current = turn(angle + at.ring + 45) < 90;
      element.setAttribute('opacity', current ? '1' : '0.62');
      frame.setAttribute('stroke', current ? '#f1e7cf' : '#8d8069');
      frame.setAttribute('stroke-width', current ? '3' : '1.6');
      // Placed on the orbit, then turned back so the artwork stays upright while the ring turns.
      element.setAttribute('transform', `rotate(${angle}) translate(0 ${-MEDALLION_ORBIT}) rotate(${-(angle + at.ring)})`);
    }
    dial.arc.setAttribute('d', arcPath(at.hour, at.minute));
    dial.hour.setAttribute('transform', `rotate(${at.hour})`);
    dial.minute.setAttribute('transform', `rotate(${at.minute})`);
    dial.second.setAttribute('transform', `rotate(${at.second})`);
    dial.second.setAttribute('visibility', showSeconds ? 'visible' : 'hidden');
    host.setAttribute('role', 'img');
    host.setAttribute('aria-label', label);
  }

  window.__sparkClockDial = { angles, arcPath, render };
})();

// Draws the hover card of a tab. Spark sizes and places the window around the card, and sends every
// paint with an increasing revision.
let latestRevision = 0;

window.setTabHoverCard = ({ revision, locale, title, memory, noPreview, picture, theme, blurActive, backdropTiles, cardLeft, cardTop }) => {
  // Initial document loading may delay an earlier paint beyond a newer one.
  if (revision < latestRevision) return;
  latestRevision = revision;
  document.documentElement.lang = locale;
  if (theme && typeof theme === 'object') {
    for (const [key, value] of Object.entries(theme)) {
      if (key.startsWith('--') && typeof value === 'string') {
        document.documentElement.style.setProperty(key, value);
      }
    }
  }
  const backdrop = document.getElementById('tab-hover-backdrop');
  const card = document.getElementById('tab-hover-card');
  const hasBackdrop = Boolean(blurActive && Array.isArray(backdropTiles) && backdropTiles.length > 0 && Number.isFinite(cardLeft) && Number.isFinite(cardTop));
  if (backdrop) {
    backdrop.textContent = '';
    if (hasBackdrop) {
      for (const tile of backdropTiles) {
        if (!tile || typeof tile.image !== 'string' || !tile.image.startsWith('data:image/') || !tile.bounds) continue;
        const img = document.createElement('img');
        img.src = tile.image;
        img.alt = '';
        img.draggable = false;
        img.style.left = `${tile.bounds.x - cardLeft}px`;
        img.style.top = `${tile.bounds.y - cardTop}px`;
        img.style.width = `${tile.bounds.width}px`;
        img.style.height = `${tile.bounds.height}px`;
        backdrop.appendChild(img);
      }
    }
    backdrop.hidden = !hasBackdrop;
  }
  card.classList.toggle('with-backdrop', hasBackdrop);
  document.getElementById('tab-hover-title').textContent = title;
  document.getElementById('tab-hover-memory').textContent = memory;
  const image = document.getElementById('tab-hover-image');
  const empty = document.getElementById('tab-hover-empty');
  // Only pictures Spark took itself are shown.
  const usable = typeof picture === 'string' && picture.startsWith('data:image/');
  if (usable) { if (image.src !== picture) image.src = picture; } else image.removeAttribute('src');
  image.hidden = !usable;
  empty.hidden = usable;
  empty.textContent = usable ? '' : noPreview;
  card.hidden = false;
};

// Cleared before the window is hidden, so showing it again never flashes the previous card.
window.hideTabHoverCard = () => {
  const backdrop = document.getElementById('tab-hover-backdrop');
  if (backdrop) { backdrop.hidden = true; backdrop.textContent = ''; }
  const image = document.getElementById('tab-hover-image');
  if (image) { image.removeAttribute('src'); image.hidden = true; }
  document.getElementById('tab-hover-card').hidden = true;
};

// Asks, once per season and year, whether the festive background (festive-season.js) should take the place
// of a background the person chose. Until they answer, their own background stays.
(() => {
  const log = (context, error) => window.__sparkLogIgnored?.(new Error(`Festive background question: ${context}: ${error?.message ?? error}`, { cause: error }));
  let labels = {};
  let language = 'en';
  // Closed with its X: asked again on the next new tab.
  let dismissed = false;
  const text = (key, fallback) => labels[`newtab.festive.${key}`] ?? fallback;

  function build() {
    const card = document.createElement('section');
    card.id = 'festive-prompt';
    card.className = 'festive-prompt';
    card.setAttribute('role', 'dialog');
    card.setAttribute('aria-labelledby', 'festive-prompt-title');
    card.setAttribute('aria-describedby', 'festive-prompt-body');
    card.hidden = true;
    card.innerHTML = `<span class="festive-prompt-icon" aria-hidden="true"></span>
      <div class="festive-prompt-text"><h2 id="festive-prompt-title"></h2><p id="festive-prompt-body"></p></div>
      <div class="festive-prompt-actions">
        <button type="button" class="festive-prompt-use" data-choice="festive"></button>
        <button type="button" class="festive-prompt-keep" data-choice="mine"></button>
      </div>
      <button type="button" class="festive-prompt-close"><svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2 2l8 8M10 2l-8 8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg></button>`;
    card.addEventListener('click', event => {
      const button = event.target.closest?.('button');
      if (!button) return;
      if (button.dataset.choice) window.__sparkFestive?.answer(button.dataset.choice);
      else dismissed = true;
      render();
    });
    document.body.append(card);
    return card;
  }

  let card = null;
  function render() {
    try {
      const festive = window.__sparkFestive;
      const show = Boolean(festive?.needsAnswer()) && !dismissed;
      if (!show) { if (card) card.hidden = true; return; }
      card ??= build();
      const season = festive.season();
      const name = text(season, { christmas: 'Christmas', newyear: 'New Year', halloween: 'Halloween', easter: 'Easter' }[season] ?? season);
      const end = festive.endsOn();
      const date = end ? new Intl.DateTimeFormat(language, { day: 'numeric', month: 'long' }).format(end) : '';
      card.dataset.season = season;
      card.querySelector('#festive-prompt-title').textContent = text('title', '{season} is here').replace('{season}', name);
      card.querySelector('#festive-prompt-body').textContent = date
        ? text('body', 'Show a festive background on the new tab instead of yours until {date}?').replace('{date}', date)
        : text('body_open', 'Show a festive background on the new tab instead of yours while the season lasts?');
      card.querySelector('.festive-prompt-use').textContent = text('use', 'Use festive background');
      card.querySelector('.festive-prompt-keep').textContent = text('keep', 'Keep mine');
      const close = card.querySelector('.festive-prompt-close');
      close.title = text('later', 'Ask me later');
      close.setAttribute('aria-label', close.title);
      card.hidden = false;
    } catch (error) { log('showing it', error); }
  }

  window.addEventListener('spark-new-tab', event => {
    labels = event.detail?.labels ?? labels;
    language = event.detail?.preferences?.language ?? language;
    render();
  });
  window.addEventListener('spark-festive-season', render);
  window.__sparkFestivePrompt = { render };
})();

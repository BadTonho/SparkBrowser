import assert from 'node:assert/strict';
import { FORM_URL } from '../../src/lib/services/error-report.js';
import { prepareTabs } from './setup.mjs';

/** The notice of an unclean exit is raised while the shell may still be loading. */
async function checkAfterCrash({ restart, until, script, withWebview }) {
  await restart({ crash: true });
  await withWebview('/error-card.html', () => until(() => script(`return document.querySelector('.card.critical .summary')?.textContent.includes('did not close normally') === true`), 'card after an unclean exit'));
}

/** The error card is its own web view over the page; its buttons act through the shell. */
export async function checkErrorCard(context) {
  const { invoke, until, script, withWebview } = context;
  await prepareTabs(context);
  const inCard = operation => withWebview('/error-card.html', operation);
  const press = action => script(`document.querySelector('[data-action="${action}"]').click(); return true`);

  await invoke('report_frontend_error', { summary: 'native error card check', details: 'first detail line', level: null });
  await inCard(async () => {
    await until(() => script(`return document.querySelector('.card .summary')?.textContent.includes('native error card check') === true`), 'error card shows the report');
    await until(() => script(`return document.visibilityState === 'visible'`), 'error card web view is shown');
    assert.ok(await script('return innerWidth <= 380 && innerHeight < 400'), 'the view is only as large as the card');
    await press('toggle-details');
    await until(() => script(`return document.querySelector('.card pre')?.textContent === 'first detail line'`), 'details open');
    await press('toggle-send');
    await until(() => script(`return Boolean(document.querySelector('[data-action="form"]') && document.querySelector('[data-action="github"]'))`), 'both reporting choices');
  });
  await inCard(() => press('form'));
  await until(async () => (await invoke('get_tabs')).tabs.some(tab => tab.url.startsWith(FORM_URL)), 'the report form opens in a new tab');
  await checkAfterCrash(context);
}

import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { FORM_REPORT_FIELD, FORM_URL } from '../../src/lib/services/error-report.js';
import { prepareTabs } from './setup.mjs';

/** Stands in for the report form: test builds only send automatic reports to a local address. */
async function localForm(ownCleanup) {
  const received = [];
  const server = createServer((request, response) => {
    let body = '';
    request.on('data', chunk => { body += chunk; });
    request.on('end', () => {
      received.push(new URLSearchParams(body).get(FORM_REPORT_FIELD) ?? '');
      response.end('ok');
    });
  });
  await new Promise(done => server.listen(0, '127.0.0.1', done));
  process.env.SPARK_AUTO_REPORT_URL = `http://127.0.0.1:${server.address().port}/formResponse`;
  ownCleanup(async () => { delete process.env.SPARK_AUTO_REPORT_URL; server.close(); });
  return received;
}

/** The first error invites the user; once turned on, errors are sent, each only once. */
async function checkAutomatic({ invoke, until, script, wait, withWebview }, received) {
  assert.equal((await invoke('get_auto_error_report')).asked, false);
  assert.equal(received.length, 0, 'nothing is sent before the user agrees');
  await withWebview('/error-card.html', async () => {
    await until(() => script(`return Boolean(document.querySelector('[data-action="auto-enable"]'))`), 'invitation to send automatically');
    await script(`document.querySelector('[data-action="auto-enable"]').click(); return true`);
    await until(() => script(`return !document.querySelector('[data-action="auto-enable"]')`), 'invitation closes');
  });
  await until(() => received.length === 1, 'the shown error is sent');
  assert.equal(received[0].split('\n')[0], '[interface] native error card check');
  assert.match(received[0], /Sent: automatically/);
  assert.equal((await invoke('get_auto_error_report')).enabled, true);
  await invoke('report_frontend_error', { summary: 'second automatic check', details: 'at https://bank.test/account', level: null });
  await until(() => received.length === 2, 'a new error is sent by itself');
  assert.doesNotMatch(received[1], /bank\.test/);
  await invoke('report_frontend_error', { summary: 'native error card check', details: 'again', level: null });
  await wait(1500);
  assert.equal(received.length, 2, 'the same error is not sent twice');
}

/** The notice of an unclean exit is raised while the shell may still be loading. */
async function checkAfterCrash({ restart, until, script, withWebview }, received) {
  await restart({ crash: true });
  await until(() => received.some(text => text.startsWith('[unclean-exit]')), 'the unclean exit is sent on the next start');
  await withWebview('/error-card.html', () => until(() => script(`return document.querySelector('.card.critical .summary')?.textContent.includes('did not close normally') === true`), 'card after an unclean exit'));
  await withWebview('/error-card.html', async () => assert.equal(await script(`return Boolean(document.querySelector('[data-action="auto-enable"]'))`), false, 'an answered invitation does not return'));
}

/** The error card is its own web view over the page; its buttons act through the shell. */
export async function checkErrorCard(context) {
  const { invoke, until, script, withWebview } = context;
  const received = await localForm(context.ownCleanup);
  await context.restart();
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
  await checkAutomatic(context, received);
  // Several cards are listed now: act on the first one reported.
  await inCard(async () => {
    await until(() => script(`return Boolean(document.querySelector('[data-action="form"]'))`), 'choices still open');
  });
  await inCard(() => press('form'));
  await until(async () => (await invoke('get_tabs')).tabs.some(tab => tab.url.startsWith(FORM_URL)), 'the report form opens in a new tab');
  await checkAfterCrash(context, received);
}

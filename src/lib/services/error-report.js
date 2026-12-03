/** Where the GitHub option opens: the new-issue page of the project repository. */
export const ISSUES_URL = 'https://github.com/BadTonho/SparkBrowser/issues/new';
/** Where the form option opens: a form anyone can send without an account. */
export const FORM_URL = 'https://docs.google.com/forms/d/e/1FAIpQLSdObtVRgOG6HM3iXVc5Q9uFnTQlOjRU75Gv6JZzND-BpcPptQ/viewform';
/** The form's "report" question. */
export const FORM_REPORT_FIELD = 'entry.2005648860';
/** Browsers and these sites reject very long addresses, so the prefilled one stays below this. */
const MAX_URL_LENGTH = 7000;
const CUT_NOTE = '\n… (cut; the full text is in spark-errors.log)';

/**
 * @typedef {{ id: string, level: string, kind: string, summary: string, details: string, version: string, os: string, time: string }} ErrorReport
 */

/**
 * Shortens the details until the address fits.
 * @param {string} details
 * @param {(details: string) => string} urlFor
 */
function fitUrl(details, urlFor) {
  let kept = details;
  let cut = false;
  while (urlFor(kept + (cut ? CUT_NOTE : '')).length > MAX_URL_LENGTH && kept.length > 0) {
    kept = kept.slice(0, Math.floor(kept.length * 0.8));
    cut = true;
  }
  return urlFor(kept + (cut ? CUT_NOTE : ''));
}

/** @param {ErrorReport} report */
const headline = (report) => `[${report.kind}] ${report.summary}`.replace(/\s+/g, ' ');

/**
 * Opening the address already sends the prefilled text to GitHub; publishing it still takes the
 * user's click there.
 * @param {ErrorReport} report
 * @returns {string} A GitHub "new issue" address already filled in.
 */
export function buildIssueUrl(report) {
  const title = headline(report).slice(0, 100);
  return fitUrl(report.details ?? '', (details) => {
    const body = [
      `**Spark version:** ${report.version}`, `**System:** ${report.os}`,
      `**Time (UTC):** ${report.time}`, `**Level:** ${report.level}`, `**Type:** ${report.kind}`, '',
      '**What happened**', report.summary, '', '**Details**', '```', details, '```', '',
      '**What were you doing when it happened?**', '', '',
    ].join('\n');
    return `${ISSUES_URL}?${new URLSearchParams({ title, body })}`;
  });
}

/**
 * Plain text, because the receiving bot shows it as a code block. It takes the first line as the
 * issue title and to group repeated errors, so that line must stay the type and summary.
 * Opening the address already sends the prefilled text to Google; submitting takes the user's click.
 * @param {ErrorReport} report
 * @returns {string} The report form's address with the report filled in.
 */
export function buildFormUrl(report) {
  return fitUrl(report.details ?? '', (details) => {
    const text = [
      headline(report), '',
      `Spark version: ${report.version}`, `System: ${report.os}`,
      `Time (UTC): ${report.time}`, `Level: ${report.level}`, '',
      'Details:', details,
    ].join('\n');
    return `${FORM_URL}?${new URLSearchParams({ usp: 'pp_url', [FORM_REPORT_FIELD]: text })}`;
  });
}

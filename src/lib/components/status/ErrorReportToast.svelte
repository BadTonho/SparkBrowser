<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "../../services/bridge/window-events";
  import { locale, t } from "../../i18n";
  import { createNewTab, isTauriRuntime } from "../../services/tauri-bridge";
  import { fetchAutoErrorReport, fetchUnseenErrors, onErrorCardAction, setAutoErrorReport, setErrorCard, type AutoErrorReport, type ErrorCardAction } from "../../services/bridge/error-card";
  import { buildFormUrl, buildIssueUrl } from "../../services/error-report.js";
  import { logIgnored } from "../../services/ignored-error";
  import { addErrorReport, dismissErrorReport, errorReports, type ErrorReport } from "../../stores/errorReportStore";

  // The card itself is a native web view (pages are drawn above the interface): this component
  // owns what it shows and acts on its buttons.
  const visible = 3;
  let expanded = $state<string | null>(null);
  let choosing = $state<string | null>(null);
  let sendFailed = $state<string | null>(null);
  let shown = false;
  let auto = $state<AutoErrorReport | null>(null);

  // Read again with each new error: it can also be changed in Settings.
  $effect(() => {
    if ($errorReports.length > 0) void fetchAutoErrorReport().then((value) => { auto = value; }).catch(logIgnored);
  });

  async function answer(enabled: boolean) {
    try {
      await setAutoErrorReport(enabled);
      if (auto) auto = { ...auto, asked: true, enabled };
    } catch (error) {
      logIgnored(error);
    }
  }

  $effect(() => {
    const reports = $errorReports;
    if (reports.length === 0) {
      if (shown) void setErrorCard(null).catch(logIgnored);
      shown = false;
      return;
    }
    shown = true;
    void setErrorCard({
      locale: $locale,
      labels: {
        region: $t("status.error_report_region"),
        dismiss: $t("status.dismiss_error_2db0"),
        view: $t("status.error_report_view"),
        hide: $t("status.error_report_hide"),
        send: $t("status.error_report_send"),
        form: $t("status.error_report_send_form"),
        github: $t("status.error_report_send_github"),
        hint: $t("status.error_report_send_hint"),
        failed: $t("status.error_report_send_failed"),
        autoQuestion: $t("status.error_report_auto_question"),
        autoDetail: $t("status.error_report_auto_detail"),
        autoEnable: $t("status.error_report_auto_enable"),
        autoLater: $t("status.error_report_auto_later"),
        autoOn: $t("status.error_report_auto_on"),
      },
      cards: reports.slice(0, visible).map((report) => ({
        id: report.id,
        critical: report.level === "critical",
        title: report.level === "critical" ? $t("status.error_report_title_critical") : $t("status.error_report_title"),
        summary: report.summary,
        details: expanded === report.id ? report.details || report.summary : "",
        expanded: expanded === report.id,
        choosing: choosing === report.id,
        failed: sendFailed === report.id,
      })),
      more: reports.length > visible ? $t("status.error_report_more", { count: reports.length - visible }) : "",
      invite: auto?.supported === true && !auto.asked,
      automatic: auto?.enabled === true,
    }).catch(logIgnored);
  });

  async function send(report: ErrorReport, buildUrl: (report: ErrorReport) => string) {
    sendFailed = null;
    try {
      await createNewTab(buildUrl(report));
      dismissErrorReport(report.id);
    } catch (error) {
      logIgnored(error);
      sendFailed = report.id;
    }
  }

  function handleAction({ action, id }: ErrorCardAction) {
    if (action === "auto-enable" || action === "auto-decline") {
      void answer(action === "auto-enable");
      return;
    }
    const report = $errorReports.find((item) => item.id === id);
    if (!report) return;
    if (action === "dismiss") dismissErrorReport(id);
    else if (action === "toggle-details") expanded = expanded === id ? null : id;
    else if (action === "toggle-send") choosing = choosing === id ? null : id;
    else if (action === "form") void send(report, buildFormUrl);
    else if (action === "github") void send(report, buildIssueUrl);
  }

  onMount(() => {
    let disposed = false;
    const stops: (() => void)[] = [];
    const keep = (stop: () => void) => { if (disposed) stop(); else stops.push(stop); };
    if (isTauriRuntime()) {
      // Asked only once listening, so nothing falls between the two; the store drops repeats.
      void listen<ErrorReport>("error-report", (event) => addErrorReport(event.payload))
        .then((stop) => { keep(stop); return fetchUnseenErrors(); })
        .then((reports) => reports.forEach(addErrorReport))
        .catch(logIgnored);
      void onErrorCardAction(handleAction).then(keep).catch(logIgnored);
    }
    return () => { disposed = true; stops.forEach((stop) => stop()); };
  });
</script>

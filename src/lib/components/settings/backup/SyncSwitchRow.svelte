<script lang="ts">
  import { backupBusy } from "../../../stores/backupStore";

  /** An option of a sync panel: what it does on the left, the same switch as the rest of Settings on the right. */
  let { label, description, testid, checked, onchange }: {
    label: string;
    description: string;
    testid: string;
    checked: boolean;
    onchange: (checked: boolean) => void;
  } = $props();
</script>

<label class="sync-row">
  <span class="sync-row-text"><span class="sync-row-label">{label}</span><span class="sync-row-desc">{description}</span></span>
  <input type="checkbox" role="switch" data-testid={testid} {checked} disabled={$backupBusy} onchange={(event) => onchange(event.currentTarget.checked)} />
</label>

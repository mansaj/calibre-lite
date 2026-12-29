<script lang="ts">
  import type { KindleSettings, KindleSettingsView } from "../filter";

  let {
    view,
    onsave,
    ontest,
    onclose,
  }: {
    view: KindleSettingsView | null;
    onsave: (settings: KindleSettings, password: string | null) => Promise<void> | void;
    ontest: (settings: KindleSettings, password: string | null) => Promise<void> | void;
    onclose: () => void;
  } = $props();

  let kindleAddress = $state(view?.settings.kindle_address ?? "");
  let smtpHost = $state(view?.settings.smtp_host ?? "");
  let smtpPort = $state(view?.settings.smtp_port ?? 465);
  let smtpUser = $state(view?.settings.smtp_user ?? "");
  let password = $state("");
  let error = $state<string | null>(null);
  let busy = $state(false);
  let note = $state<string | null>(null);

  function draft(): KindleSettings | null {
    if (!kindleAddress.trim().toLowerCase().endsWith("@kindle.com")) {
      error = "Kindle address must end in @kindle.com";
      return null;
    }
    if (!smtpHost.trim() || !smtpUser.trim() || !Number(smtpPort)) {
      error = "SMTP host, port and username are required";
      return null;
    }
    return {
      kindle_address: kindleAddress.trim(),
      smtp_host: smtpHost.trim(),
      smtp_port: Number(smtpPort),
      smtp_user: smtpUser.trim(),
    };
  }

  async function save() {
    error = null;
    note = null;
    const settings = draft();
    if (!settings) {
      return;
    }
    busy = true;
    try {
      await onsave(settings, password.trim() === "" ? null : password);
      password = "";
      note = "Saved";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function test() {
    error = null;
    note = null;
    const settings = draft();
    if (!settings) {
      return;
    }
    busy = true;
    try {
      await ontest(settings, password.trim() === "" ? null : password);
      note = "SMTP connection succeeded";
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="overlay" role="dialog" aria-label="Kindle settings">
  <div class="sheet">
    <h2>Send to Kindle settings</h2>
    <p class="hint">Uses your own mail account to email books to your Kindle address.</p>
    <label>Kindle address <input bind:value={kindleAddress} placeholder="you@kindle.com" /></label>
    <label>SMTP host <input bind:value={smtpHost} placeholder="smtp.gmail.com" /></label>
    <label>SMTP port <input type="number" bind:value={smtpPort} /></label>
    <label>SMTP username <input bind:value={smtpUser} placeholder="you@example.com" /></label>
    <label>
      SMTP password {#if view?.has_password}<span class="hint">(saved — leave blank to keep)</span>{/if}
      <input type="password" bind:value={password} autocomplete="off" />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if note}<p class="note" role="status">{note}</p>{/if}
    <div class="actions">
      <button onclick={onclose}>Close</button>
      <button disabled={busy} onclick={test}>Test connection</button>
      <button class="primary" disabled={busy} onclick={save}>Save</button>
    </div>
  </div>
</div>

<script lang="ts">
  import { post } from "../lib/api";
  import Logo from "../lib/Logo.svelte";
  import { qrMatrix, qrPath } from "../lib/qr";

  let { onlogin }: { onlogin: () => void } = $props();

  type Step = "pass" | "code" | "setup" | "codes";
  let step: Step = $state("pass");
  let username = $state("");
  let password = $state("");
  let code = $state("");
  let pending = "";
  let secret = $state("");
  let uri = $state("");
  let backupCodes: string[] = $state([]);
  let error = $state("");
  let busy = $state(false);

  const qr = $derived(uri ? qrMatrix(uri) : null);
  const spaced = $derived(secret.replace(/(.{4})/g, "$1 ").trim());

  async function submitPassword(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      const r = await post("/login", { username, password });
      pending = r.pending;
      password = "";
      if (r.step === "setup") {
        secret = r.secret;
        uri = r.uri;
        step = "setup";
      } else {
        step = "code";
      }
    } catch (err) {
      error = (err as Error).message;
    } finally {
      busy = false;
    }
  }

  async function submitCode(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      const r = await post("/login/code", { pending, code: code.replace(/\s/g, "") });
      code = "";
      if (r.backupCodes?.length) {
        backupCodes = r.backupCodes;
        step = "codes";
      } else {
        onlogin();
      }
    } catch (err) {
      error = (err as Error).message;
      if (/wygasł|od nowa/i.test(error)) step = "pass";
    } finally {
      busy = false;
    }
  }
</script>

<div class="bg">
  <div class="box">
    <div class="row brand">
      <Logo size={48} />
      <div>
        <h1>Panel Blop</h1>
        <div class="muted">Zaloguj się kontem admina</div>
      </div>
    </div>

    {#if step === "pass"}
      <form onsubmit={submitPassword} class="stack">
        <div class="field">
          <label for="u">Nick</label>
          <input id="u" class="input" autocomplete="username" bind:value={username} required maxlength="64" />
        </div>
        <div class="field">
          <label for="p">Hasło</label>
          <input id="p" class="input" type="password" autocomplete="current-password" bind:value={password} required />
        </div>
        {#if error}<div class="err" role="alert">{error}</div>{/if}
        <button class="btn primary lg" disabled={busy}>Dalej</button>
      </form>
    {:else if step === "code" || step === "setup"}
      <form onsubmit={submitCode} class="stack">
        {#if step === "setup"}
          <p>Pierwsze logowanie: zeskanuj kod w aplikacji uwierzytelniającej (np. Google Authenticator, Aegis) i wpisz 6 cyfr.</p>
          <div class="row" style="gap: 16px; flex-wrap: nowrap">
            {#if qr}
              <svg class="qr" viewBox="-2 -2 {qr.length + 4} {qr.length + 4}" role="img" aria-label="Kod QR do aplikacji">
                <rect x="-2" y="-2" width={qr.length + 4} height={qr.length + 4} fill="#fff" />
                <path d={qrPath(qr)} fill="#111" />
              </svg>
            {/if}
            <div class="small muted">Albo wpisz klucz ręcznie:<br /><code class="key">{spaced}</code></div>
          </div>
        {:else}
          <p>Wpisz 6 cyfr z aplikacji uwierzytelniającej albo jeden z kodów zapasowych.</p>
        {/if}
        <div class="field">
          <label for="c">Kod z aplikacji</label>
          <input id="c" class="input code" inputmode="numeric" autocomplete="one-time-code" placeholder="000 000" bind:value={code} required maxlength="16" />
        </div>
        {#if error}<div class="err" role="alert">{error}</div>{/if}
        <button class="btn primary lg" disabled={busy}>{step === "setup" ? "Włącz i zaloguj" : "Zaloguj"}</button>
        {#if step === "setup"}<p class="small muted">Po włączeniu panel pokaże 8 kodów zapasowych do zapisania.</p>{/if}
        <button type="button" class="link muted small" onclick={() => ((step = "pass"), (error = ""))}>← Inne konto</button>
      </form>
    {:else}
      <div class="stack">
        <p><b>Kody zapasowe.</b> Zapisz je w bezpiecznym miejscu — każdy działa raz, gdy nie masz telefonu. Więcej ich nie zobaczysz.</p>
        <div class="codes mono">
          {#each backupCodes as c}<span>{c}</span>{/each}
        </div>
        <button class="btn" onclick={() => navigator.clipboard?.writeText(backupCodes.join("\n"))}>Kopiuj</button>
        <button class="btn primary lg" onclick={onlogin}>Zapisałem, dalej</button>
      </div>
    {/if}

    <p class="small muted foot">
      Tylko konto admina z serwera kont Blop. Sesja trwa 12 godzin albo do godziny bez aktywności. Wymagany kod z aplikacji. Po 5
      błędnych próbach logowanie jest zablokowane na 15 minut.
    </p>
  </div>
</div>

<style>
  .bg {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px 16px;
    background:
      linear-gradient(to bottom, transparent calc(100% - 88px), #22b457 calc(100% - 88px), #22b457 calc(100% - 56px), #1f8a45 calc(100% - 56px)),
      var(--color-bg-base);
  }
  .box {
    width: min(420px, 100%);
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-default);
    border-radius: 12px;
    padding: 32px;
    box-shadow: var(--shadow-modal);
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .brand {
    gap: 14px;
    flex-wrap: nowrap;
  }
  h1 {
    font-family: var(--font-family-display);
    font-size: 28px;
    margin: 0;
    letter-spacing: 0.04em;
  }
  p {
    margin: 0;
  }
  .qr {
    width: 132px;
    height: 132px;
    border-radius: 6px;
    flex-shrink: 0;
    shape-rendering: crispEdges;
  }
  .key {
    color: var(--color-text-primary);
    word-break: break-all;
  }
  .code {
    text-align: center;
    font-size: 22px;
    letter-spacing: 0.2em;
    height: 44px;
  }
  .codes {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    background: #0e1013;
    padding: 14px;
    border-radius: 6px;
    font-size: 15px;
  }
  .foot {
    margin-top: 4px;
  }
</style>

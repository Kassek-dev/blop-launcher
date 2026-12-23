<!-- Settings → About → Licences (ADR-0018): the app's licence, the main libraries and the bundled fonts' OFL text. -->
<script lang="ts">
  import fontsOfl from "../../assets/licenses/fonts-OFL.txt?raw";
  import { t } from "../i18n";

  const libs: [string, string][] = [
    ["Tauri 2, @tauri-apps/api", "Apache-2.0 OR MIT"],
    ["Svelte 5", "MIT"],
    ["tokio", "MIT"],
    ["reqwest, serde, keyring, sha1, sha2", "MIT OR Apache-2.0"],
    ["rustls", "Apache-2.0 OR ISC OR MIT"],
    ["zip, specta, tauri-specta", "MIT"],
    ["skinview3d, three.js", "MIT"],
    ["Inter, Pixelify Sans, JetBrains Mono", "SIL OFL 1.1"],
    ["authlib-injector 1.2.8", "AGPL-3.0"],
  ];
</script>

<details class="lic">
  <summary>{t("settings.licenses")}</summary>
  <p class="sub">{t("settings.licensesApp")}</p>
  <table>
    <tbody>
      {#each libs as [name, lic] (name)}
        <tr><td>{name}</td><td class="mono">{lic}</td></tr>
      {/each}
    </tbody>
  </table>
  <p class="sub">{t("settings.licensesAuthlib")}</p>
  <details>
    <summary>{t("settings.licensesFonts")}</summary>
    <pre>{fontsOfl}</pre>
  </details>
</details>

<style>
  .lic {
    padding: 12px 20px 16px;
    border-top: 1px solid var(--color-border-subtle);
  }
  summary {
    cursor: pointer;
    font-weight: 600;
  }
  .sub {
    margin: 8px 0;
    color: var(--color-text-secondary);
    font-size: var(--font-size-sm);
  }
  table {
    border-collapse: collapse;
    font-size: var(--font-size-sm);
  }
  td {
    padding: 2px 16px 2px 0;
    color: var(--color-text-secondary);
  }
  .mono {
    font-family: var(--font-family-mono);
    font-size: var(--font-size-xs);
  }
  pre {
    max-height: 240px;
    overflow: auto;
    padding: 12px;
    border-radius: var(--radius-md);
    background: var(--color-bg-elevated);
    font-size: var(--font-size-xs);
    white-space: pre-wrap;
  }
</style>

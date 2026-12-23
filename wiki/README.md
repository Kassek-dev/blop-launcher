# Wiki Blop Launcher

Baza wiedzy potrzebna do zaprojektowania i zbudowania launchera. Zasady pisania: [CONVENTIONS.md](CONVENTIONS.md).
Graf zależności: [GRAPH.md](GRAPH.md).

## Jak czytać

1. Zacznij od [wizji](01-project/vision.md) i [wymagań](01-project/requirements.md).
2. Wiedza techniczna o grze: `02-minecraft/` → o modach: `03-modding/` → mechanizmy launchera: `04-launcher/`.
3. Decyzje produktowe i projektowe: `05-design/`, `06-tech/`, `07-product/`, `08-architecture/`.
4. Każda strona ma sekcję **Powiązane** i pole `depends_on` — idź „w dół” zależności, jeśli czegoś nie rozumiesz.

## Statusy

⚪ `stub` — szkielet · 🟡 `draft` — treść niezweryfikowana · 🟢 `verified` — sprawdzone w źródłach.
ADR: 🟡 `proposed` · 🟢 `accepted` · 🔴 `rejected` · ⚫ `superseded`.

## Utrzymanie

```bash
python3 tools/wiki.py new <folder> <id> "<Tytuł>"   # nowa strona
python3 tools/wiki.py index                         # odśwież indeks i graf
python3 tools/wiki.py check                         # walidacja
```

## Indeks stron

<!-- INDEX:START -->

_Sekcja generowana przez `python3 tools/wiki.py index` — nie edytuj ręcznie._

### `01-project/` — project

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Słownik pojęć](01-project/glossary.md) | 🟢 verified | — | — |
| [Wymagania](01-project/requirements.md) | 🟢 verified | [vision](01-project/vision.md) | [ADR-0010](01-project/decisions/ADR-0010.md), [features](07-product/features.md), [tech-stack-options](06-tech/tech-stack-options.md), [views](07-product/views.md) |
| [Wizja projektu](01-project/vision.md) | 🟢 verified | — | [architecture-overview](08-architecture/architecture-overview.md), [design-references](05-design/design-references.md), [requirements](01-project/requirements.md) |

### `01-project/decisions/` — decision

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Struktura wiki i sposób dokumentowania](01-project/decisions/ADR-0001.md) | 🟢 accepted | — | — |
| [Stos technologiczny launchera](01-project/decisions/ADR-0002.md) | 🟢 accepted | [tech-stack-options](06-tech/tech-stack-options.md) | [ADR-0004](01-project/decisions/ADR-0004.md) |
| [Model kont — wszyscy gracze przez konta Blop (Drasl)](01-project/decisions/ADR-0003.md) | 🟢 accepted | [mc-auth-offline](02-minecraft/mc-auth-offline.md) | [ADR-0009](01-project/decisions/ADR-0009.md), [ADR-0014](01-project/decisions/ADR-0014.md), [ADR-0022](01-project/decisions/ADR-0022.md) |
| [Framework UI](01-project/decisions/ADR-0004.md) | 🟢 accepted | [ADR-0002](01-project/decisions/ADR-0002.md), [design-system](05-design/design-system.md) | [app-structure](08-architecture/app-structure.md) |
| [Zakres MVP](01-project/decisions/ADR-0005.md) | 🟢 accepted | [mvp](07-product/mvp.md) | — |
| [Format katalogu i manifestu v1 oraz podpis](01-project/decisions/ADR-0006.md) | 🟢 accepted | [modpack-manifest](03-modding/modpack-manifest.md) | [ADR-0009](01-project/decisions/ADR-0009.md), [ADR-0021](01-project/decisions/ADR-0021.md), [data-flows](08-architecture/data-flows.md), [pack-builder](08-architecture/pack-builder.md) |
| [Monorepo i wdrożenie serwera (Proxmox, WireGuard, Caddy)](01-project/decisions/ADR-0007.md) | 🟢 accepted | [architecture-overview](08-architecture/architecture-overview.md) | [ADR-0009](01-project/decisions/ADR-0009.md), [ADR-0011](01-project/decisions/ADR-0011.md), [ADR-0012](01-project/decisions/ADR-0012.md), [ci-release](08-architecture/ci-release.md), [deployment](08-architecture/deployment.md), [server-setup-guide](08-architecture/server-setup-guide.md), [vps-server](08-architecture/vps-server.md) |
| [Dystrybucja i środowisko uruchomieniowe launchera](01-project/decisions/ADR-0008.md) | 🟢 accepted | [self-update](04-launcher/self-update.md), [mc-java-runtime](02-minecraft/mc-java-runtime.md) | [app-structure](08-architecture/app-structure.md), [ci-release](08-architecture/ci-release.md), [data-flows](08-architecture/data-flows.md), [secrets-storage](04-launcher/secrets-storage.md) |
| [Usługa blop-hub: znajomi, obecność online, zgłoszenia awarii](01-project/decisions/ADR-0009.md) | 🟢 accepted | [ADR-0003](01-project/decisions/ADR-0003.md), [ADR-0006](01-project/decisions/ADR-0006.md), [ADR-0007](01-project/decisions/ADR-0007.md) | [ADR-0013](01-project/decisions/ADR-0013.md), [ADR-0014](01-project/decisions/ADR-0014.md), [ADR-0017](01-project/decisions/ADR-0017.md), [ADR-0022](01-project/decisions/ADR-0022.md), [deployment](08-architecture/deployment.md) |
| [Lokalne paczki gracza](01-project/decisions/ADR-0010.md) | 🟢 accepted | [requirements](01-project/requirements.md), [features](07-product/features.md) | [ADR-0015](01-project/decisions/ADR-0015.md), [ADR-0016](01-project/decisions/ADR-0016.md), [ADR-0018](01-project/decisions/ADR-0018.md) |
| [Instalator i program zarządzania serwerem (blopctl)](01-project/decisions/ADR-0011.md) | 🟢 accepted | [ADR-0007](01-project/decisions/ADR-0007.md), [deployment](08-architecture/deployment.md) | [ADR-0012](01-project/decisions/ADR-0012.md), [ADR-0019](01-project/decisions/ADR-0019.md), [ADR-0020](01-project/decisions/ADR-0020.md), [ADR-0021](01-project/decisions/ADR-0021.md), [blopctl](08-architecture/blopctl.md) |
| [Serwer gry w blopctl](01-project/decisions/ADR-0012.md) | 🟢 accepted | [ADR-0011](01-project/decisions/ADR-0011.md), [ADR-0007](01-project/decisions/ADR-0007.md) | [ADR-0013](01-project/decisions/ADR-0013.md), [ADR-0019](01-project/decisions/ADR-0019.md), [ADR-0020](01-project/decisions/ADR-0020.md), [game-server](08-architecture/game-server.md) |
| [Dołącz do znajomego (F-35)](01-project/decisions/ADR-0013.md) | 🟢 accepted | [ADR-0009](01-project/decisions/ADR-0009.md), [ADR-0012](01-project/decisions/ADR-0012.md) | — |
| [Peleryny: hasło przy zmianie i galeria admina](01-project/decisions/ADR-0014.md) | 🟢 accepted | [ADR-0003](01-project/decisions/ADR-0003.md), [ADR-0009](01-project/decisions/ADR-0009.md) | — |
| [Architektura paczek lokalnych (0.6.0)](01-project/decisions/ADR-0015.md) | 🟢 accepted | [ADR-0010](01-project/decisions/ADR-0010.md), [modrinth-api](03-modding/modrinth-api.md), [mod-sync](04-launcher/mod-sync.md) | [ADR-0016](01-project/decisions/ADR-0016.md), [ADR-0017](01-project/decisions/ADR-0017.md), [ADR-0018](01-project/decisions/ADR-0018.md) |
| [Paczki ze znajomymi (0.7.0)](01-project/decisions/ADR-0016.md) | 🟢 accepted | [ADR-0010](01-project/decisions/ADR-0010.md), [ADR-0015](01-project/decisions/ADR-0015.md) | [ADR-0017](01-project/decisions/ADR-0017.md), [ADR-0018](01-project/decisions/ADR-0018.md) |
| [Architektura paczek ze znajomymi (0.7.0)](01-project/decisions/ADR-0017.md) | 🟢 accepted | [ADR-0016](01-project/decisions/ADR-0016.md), [ADR-0015](01-project/decisions/ADR-0015.md), [ADR-0009](01-project/decisions/ADR-0009.md) | — |
| [Zakres 0.8.0: import .mrpack, blopctl, logo, wiki](01-project/decisions/ADR-0018.md) | 🟢 accepted | [ADR-0010](01-project/decisions/ADR-0010.md), [ADR-0015](01-project/decisions/ADR-0015.md), [ADR-0016](01-project/decisions/ADR-0016.md) | [ADR-0019](01-project/decisions/ADR-0019.md), [ADR-0021](01-project/decisions/ADR-0021.md) |
| [Panel www admina (F-48)](01-project/decisions/ADR-0019.md) | 🟢 accepted | [ADR-0011](01-project/decisions/ADR-0011.md), [ADR-0012](01-project/decisions/ADR-0012.md), [ADR-0018](01-project/decisions/ADR-0018.md) | [ADR-0020](01-project/decisions/ADR-0020.md), [admin-panel](08-architecture/admin-panel.md) |
| [Architektura panelu www admina](01-project/decisions/ADR-0020.md) | 🟢 accepted | [ADR-0019](01-project/decisions/ADR-0019.md), [ADR-0011](01-project/decisions/ADR-0011.md), [ADR-0012](01-project/decisions/ADR-0012.md) | [ADR-0021](01-project/decisions/ADR-0021.md), [ADR-0022](01-project/decisions/ADR-0022.md), [admin-panel](08-architecture/admin-panel.md) |
| [Mody z plików na serwerze, Modrinth jedynym źródłem zewnętrznym](01-project/decisions/ADR-0021.md) | 🟢 accepted | [ADR-0006](01-project/decisions/ADR-0006.md), [ADR-0011](01-project/decisions/ADR-0011.md), [ADR-0018](01-project/decisions/ADR-0018.md), [ADR-0020](01-project/decisions/ADR-0020.md) | — |
| [Zmiana nicku gracza przez serwer Blop](01-project/decisions/ADR-0022.md) | 🟢 accepted | [ADR-0003](01-project/decisions/ADR-0003.md), [ADR-0009](01-project/decisions/ADR-0009.md), [ADR-0020](01-project/decisions/ADR-0020.md), [drasl-auth-server](02-minecraft/drasl-auth-server.md) | — |

### `02-minecraft/` — minecraft

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Drasl — serwer kont Blop (Yggdrasil)](02-minecraft/drasl-auth-server.md) | 🟢 verified | [mc-auth-offline](02-minecraft/mc-auth-offline.md) | [ADR-0022](01-project/decisions/ADR-0022.md), [secrets-storage](04-launcher/secrets-storage.md) |
| [Logowanie kontem Microsoft (premium)](02-minecraft/mc-auth-microsoft.md) | 🟢 verified | — | — |
| [Konta non-premium (offline)](02-minecraft/mc-auth-offline.md) | 🟢 verified | — | [ADR-0003](01-project/decisions/ADR-0003.md), [drasl-auth-server](02-minecraft/drasl-auth-server.md) |
| [Pliki gry — biblioteki, assety, natives](02-minecraft/mc-game-files.md) | 🟢 verified | [mc-version-manifest](02-minecraft/mc-version-manifest.md) | [mc-launch-process](02-minecraft/mc-launch-process.md), [mc-logs-crashes](02-minecraft/mc-logs-crashes.md), [mod-sync](04-launcher/mod-sync.md) |
| [Środowisko Java (JRE) dla gry](02-minecraft/mc-java-runtime.md) | 🟢 verified | [mc-version-manifest](02-minecraft/mc-version-manifest.md) | [ADR-0008](01-project/decisions/ADR-0008.md), [mc-launch-process](02-minecraft/mc-launch-process.md) |
| [Proces uruchamiania gry](02-minecraft/mc-launch-process.md) | 🟢 verified | [mc-version-manifest](02-minecraft/mc-version-manifest.md), [mc-game-files](02-minecraft/mc-game-files.md), [mc-java-runtime](02-minecraft/mc-java-runtime.md) | [mc-logs-crashes](02-minecraft/mc-logs-crashes.md) |
| [Logi i awarie gry](02-minecraft/mc-logs-crashes.md) | 🟡 draft | [mc-launch-process](02-minecraft/mc-launch-process.md), [mc-game-files](02-minecraft/mc-game-files.md) | — |
| [Manifest wersji i version JSON](02-minecraft/mc-version-manifest.md) | 🟢 verified | — | [mc-game-files](02-minecraft/mc-game-files.md), [mc-java-runtime](02-minecraft/mc-java-runtime.md), [mc-launch-process](02-minecraft/mc-launch-process.md), [mod-loaders](03-modding/mod-loaders.md) |

### `03-modding/` — modding

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Loadery modów (Fabric, Quilt, Forge, NeoForge)](03-modding/mod-loaders.md) | 🟢 verified | [mc-version-manifest](02-minecraft/mc-version-manifest.md) | [modpack-manifest](03-modding/modpack-manifest.md), [modrinth-api](03-modding/modrinth-api.md) |
| [Istniejące formaty paczek (.mrpack)](03-modding/modpack-formats.md) | 🟢 verified | [modrinth-api](03-modding/modrinth-api.md) | [modpack-manifest](03-modding/modpack-manifest.md) |
| [Manifest paczki Blop Launcher (format serwera)](03-modding/modpack-manifest.md) | 🟢 verified | [modpack-formats](03-modding/modpack-formats.md), [mod-loaders](03-modding/mod-loaders.md) | [ADR-0006](01-project/decisions/ADR-0006.md), [architecture-overview](08-architecture/architecture-overview.md), [game-server](08-architecture/game-server.md), [instance-settings](04-launcher/instance-settings.md), [mod-sync](04-launcher/mod-sync.md), [pack-builder](08-architecture/pack-builder.md), [vps-server](08-architecture/vps-server.md) |
| [Modrinth API](03-modding/modrinth-api.md) | 🟢 verified | [mod-loaders](03-modding/mod-loaders.md) | [ADR-0015](01-project/decisions/ADR-0015.md), [modpack-formats](03-modding/modpack-formats.md) |

### `04-launcher/` — launcher

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Ustawienia instancji (per paczka)](04-launcher/instance-settings.md) | 🟢 verified | [modpack-manifest](03-modding/modpack-manifest.md) | — |
| [Istniejące launchery — referencje](04-launcher/launcher-references.md) | 🟢 verified | — | — |
| [Synchronizacja paczki z manifestem](04-launcher/mod-sync.md) | 🟢 verified | [modpack-manifest](03-modding/modpack-manifest.md), [mc-game-files](02-minecraft/mc-game-files.md) | [ADR-0015](01-project/decisions/ADR-0015.md) |
| [Przechowywanie tokenów i sekretów](04-launcher/secrets-storage.md) | 🟢 verified | [drasl-auth-server](02-minecraft/drasl-auth-server.md), [ADR-0008](01-project/decisions/ADR-0008.md) | — |
| [Samoaktualizacja launchera](04-launcher/self-update.md) | 🟢 verified | — | [ADR-0008](01-project/decisions/ADR-0008.md) |

### `05-design/` — design

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Referencje wizualne](05-design/design-references.md) | 🟢 verified | [vision](01-project/vision.md) | [design-system](05-design/design-system.md) |
| [Design system — tokeny, typografia, komponenty](05-design/design-system.md) | 🟢 verified | [design-references](05-design/design-references.md) | [ADR-0004](01-project/decisions/ADR-0004.md) |

### `06-tech/` — tech

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Opcje stosu technologicznego](06-tech/tech-stack-options.md) | 🟢 verified | [requirements](01-project/requirements.md) | [ADR-0002](01-project/decisions/ADR-0002.md) |

### `07-product/` — product

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Lista funkcjonalności](07-product/features.md) | 🟢 verified | [requirements](01-project/requirements.md), [views](07-product/views.md) | [ADR-0010](01-project/decisions/ADR-0010.md), [mvp](07-product/mvp.md) |
| [Zakres MVP](07-product/mvp.md) | 🟢 verified | [features](07-product/features.md) | [ADR-0005](01-project/decisions/ADR-0005.md), [implementation-readiness](08-architecture/implementation-readiness.md) |
| [Lista widoków](07-product/views.md) | 🟢 verified | [requirements](01-project/requirements.md) | [features](07-product/features.md) |

### `08-architecture/` — architecture

| Strona | Status | Zależy od | Używane przez |
|--------|--------|-----------|---------------|
| [Panel www admina (blop-panel, blop-agent)](08-architecture/admin-panel.md) | 🟡 draft | [ADR-0019](01-project/decisions/ADR-0019.md), [ADR-0020](01-project/decisions/ADR-0020.md), [blopctl](08-architecture/blopctl.md) | — |
| [Struktura aplikacji (moduły, foldery)](08-architecture/app-structure.md) | 🟢 verified | [architecture-overview](08-architecture/architecture-overview.md), [ADR-0004](01-project/decisions/ADR-0004.md), [ADR-0008](01-project/decisions/ADR-0008.md) | — |
| [Architektura — przegląd systemu](08-architecture/architecture-overview.md) | 🟢 verified | [vision](01-project/vision.md), [modpack-manifest](03-modding/modpack-manifest.md) | [ADR-0007](01-project/decisions/ADR-0007.md), [app-structure](08-architecture/app-structure.md), [data-flows](08-architecture/data-flows.md), [implementation-readiness](08-architecture/implementation-readiness.md) |
| [blopctl — instalator i program zarządzania serwerem](08-architecture/blopctl.md) | 🟢 verified | [ADR-0011](01-project/decisions/ADR-0011.md), [vps-server](08-architecture/vps-server.md), [deployment](08-architecture/deployment.md) | [admin-panel](08-architecture/admin-panel.md), [game-server](08-architecture/game-server.md) |
| [CI/CD i wydania](08-architecture/ci-release.md) | 🟢 verified | [ADR-0007](01-project/decisions/ADR-0007.md), [ADR-0008](01-project/decisions/ADR-0008.md) | [deployment](08-architecture/deployment.md) |
| [Przepływy danych](08-architecture/data-flows.md) | 🟢 verified | [architecture-overview](08-architecture/architecture-overview.md), [ADR-0006](01-project/decisions/ADR-0006.md), [ADR-0008](01-project/decisions/ADR-0008.md) | — |
| [Wdrożenie, konfiguracja dev/produkcja i kopie zapasowe](08-architecture/deployment.md) | 🟢 verified | [vps-server](08-architecture/vps-server.md), [ci-release](08-architecture/ci-release.md), [ADR-0007](01-project/decisions/ADR-0007.md), [ADR-0009](01-project/decisions/ADR-0009.md) | [ADR-0011](01-project/decisions/ADR-0011.md), [blopctl](08-architecture/blopctl.md), [server-setup-guide](08-architecture/server-setup-guide.md) |
| [Serwer gry (blopctl game)](08-architecture/game-server.md) | 🟢 verified | [ADR-0012](01-project/decisions/ADR-0012.md), [blopctl](08-architecture/blopctl.md), [modpack-manifest](03-modding/modpack-manifest.md) | — |
| [Gotowość do wdrożenia — luki i spike'i](08-architecture/implementation-readiness.md) | 🟢 verified | [architecture-overview](08-architecture/architecture-overview.md), [mvp](07-product/mvp.md) | — |
| [Narzędzie admina paczek (blopctl pack, dawniej pack-builder)](08-architecture/pack-builder.md) | 🟢 verified | [modpack-manifest](03-modding/modpack-manifest.md), [ADR-0006](01-project/decisions/ADR-0006.md) | — |
| [Instrukcja krok po kroku — serwer Blop od czystego Ubuntu Server](08-architecture/server-setup-guide.md) | 🟢 verified | [deployment](08-architecture/deployment.md), [vps-server](08-architecture/vps-server.md), [ADR-0007](01-project/decisions/ADR-0007.md) | — |
| [Serwer VPS — hosting paczek i narzędzie admina](08-architecture/vps-server.md) | 🟢 verified | [modpack-manifest](03-modding/modpack-manifest.md), [ADR-0007](01-project/decisions/ADR-0007.md) | [blopctl](08-architecture/blopctl.md), [deployment](08-architecture/deployment.md), [server-setup-guide](08-architecture/server-setup-guide.md) |

<!-- INDEX:END -->

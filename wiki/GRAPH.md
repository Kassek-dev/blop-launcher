# Graf zależności wiki

_Generowany przez `python3 tools/wiki.py index`. Strzałka A → B oznacza: A zależy od B (`depends_on`)._

```mermaid
graph LR
  subgraph project[01-project]
    glossary["glossary"]
    requirements["requirements"]
    vision["vision"]
  end
  subgraph decision[01-project/decisions]
    ADR_0001["ADR-0001"]
    ADR_0002["ADR-0002"]
    ADR_0003["ADR-0003"]
    ADR_0004["ADR-0004"]
    ADR_0005["ADR-0005"]
    ADR_0006["ADR-0006"]
    ADR_0007["ADR-0007"]
    ADR_0008["ADR-0008"]
    ADR_0009["ADR-0009"]
    ADR_0010["ADR-0010"]
    ADR_0011["ADR-0011"]
    ADR_0012["ADR-0012"]
    ADR_0013["ADR-0013"]
    ADR_0014["ADR-0014"]
    ADR_0015["ADR-0015"]
    ADR_0016["ADR-0016"]
    ADR_0017["ADR-0017"]
    ADR_0018["ADR-0018"]
    ADR_0019["ADR-0019"]
    ADR_0020["ADR-0020"]
    ADR_0021["ADR-0021"]
    ADR_0022["ADR-0022"]
  end
  subgraph minecraft[02-minecraft]
    drasl_auth_server["drasl-auth-server"]
    mc_auth_microsoft["mc-auth-microsoft"]
    mc_auth_offline["mc-auth-offline"]
    mc_game_files["mc-game-files"]
    mc_java_runtime["mc-java-runtime"]
    mc_launch_process["mc-launch-process"]
    mc_logs_crashes["mc-logs-crashes"]
    mc_version_manifest["mc-version-manifest"]
  end
  subgraph modding[03-modding]
    mod_loaders["mod-loaders"]
    modpack_formats["modpack-formats"]
    modpack_manifest["modpack-manifest"]
    modrinth_api["modrinth-api"]
  end
  subgraph launcher[04-launcher]
    instance_settings["instance-settings"]
    launcher_references["launcher-references"]
    mod_sync["mod-sync"]
    secrets_storage["secrets-storage"]
    self_update["self-update"]
  end
  subgraph design[05-design]
    design_references["design-references"]
    design_system["design-system"]
  end
  subgraph tech[06-tech]
    tech_stack_options["tech-stack-options"]
  end
  subgraph product[07-product]
    features["features"]
    mvp["mvp"]
    views["views"]
  end
  subgraph architecture[08-architecture]
    admin_panel["admin-panel"]
    app_structure["app-structure"]
    architecture_overview["architecture-overview"]
    blopctl["blopctl"]
    ci_release["ci-release"]
    data_flows["data-flows"]
    deployment["deployment"]
    game_server["game-server"]
    implementation_readiness["implementation-readiness"]
    pack_builder["pack-builder"]
    server_setup_guide["server-setup-guide"]
    vps_server["vps-server"]
  end
  ADR_0002 --> tech_stack_options
  ADR_0003 --> mc_auth_offline
  ADR_0004 --> ADR_0002
  ADR_0004 --> design_system
  ADR_0005 --> mvp
  ADR_0006 --> modpack_manifest
  ADR_0007 --> architecture_overview
  ADR_0008 --> self_update
  ADR_0008 --> mc_java_runtime
  ADR_0009 --> ADR_0003
  ADR_0009 --> ADR_0006
  ADR_0009 --> ADR_0007
  ADR_0010 --> requirements
  ADR_0010 --> features
  ADR_0011 --> ADR_0007
  ADR_0011 --> deployment
  ADR_0012 --> ADR_0011
  ADR_0012 --> ADR_0007
  ADR_0013 --> ADR_0009
  ADR_0013 --> ADR_0012
  ADR_0014 --> ADR_0003
  ADR_0014 --> ADR_0009
  ADR_0015 --> ADR_0010
  ADR_0015 --> modrinth_api
  ADR_0015 --> mod_sync
  ADR_0016 --> ADR_0010
  ADR_0016 --> ADR_0015
  ADR_0017 --> ADR_0016
  ADR_0017 --> ADR_0015
  ADR_0017 --> ADR_0009
  ADR_0018 --> ADR_0010
  ADR_0018 --> ADR_0015
  ADR_0018 --> ADR_0016
  ADR_0019 --> ADR_0011
  ADR_0019 --> ADR_0012
  ADR_0019 --> ADR_0018
  ADR_0020 --> ADR_0019
  ADR_0020 --> ADR_0011
  ADR_0020 --> ADR_0012
  ADR_0021 --> ADR_0006
  ADR_0021 --> ADR_0011
  ADR_0021 --> ADR_0018
  ADR_0021 --> ADR_0020
  ADR_0022 --> ADR_0003
  ADR_0022 --> ADR_0009
  ADR_0022 --> ADR_0020
  ADR_0022 --> drasl_auth_server
  requirements --> vision
  drasl_auth_server --> mc_auth_offline
  mc_game_files --> mc_version_manifest
  mc_java_runtime --> mc_version_manifest
  mc_launch_process --> mc_version_manifest
  mc_launch_process --> mc_game_files
  mc_launch_process --> mc_java_runtime
  mc_logs_crashes --> mc_launch_process
  mc_logs_crashes --> mc_game_files
  mod_loaders --> mc_version_manifest
  modpack_formats --> modrinth_api
  modpack_manifest --> modpack_formats
  modpack_manifest --> mod_loaders
  modrinth_api --> mod_loaders
  instance_settings --> modpack_manifest
  mod_sync --> modpack_manifest
  mod_sync --> mc_game_files
  secrets_storage --> drasl_auth_server
  secrets_storage --> ADR_0008
  design_references --> vision
  design_system --> design_references
  tech_stack_options --> requirements
  features --> requirements
  features --> views
  mvp --> features
  views --> requirements
  admin_panel --> ADR_0019
  admin_panel --> ADR_0020
  admin_panel --> blopctl
  app_structure --> architecture_overview
  app_structure --> ADR_0004
  app_structure --> ADR_0008
  architecture_overview --> vision
  architecture_overview --> modpack_manifest
  blopctl --> ADR_0011
  blopctl --> vps_server
  blopctl --> deployment
  ci_release --> ADR_0007
  ci_release --> ADR_0008
  data_flows --> architecture_overview
  data_flows --> ADR_0006
  data_flows --> ADR_0008
  deployment --> vps_server
  deployment --> ci_release
  deployment --> ADR_0007
  deployment --> ADR_0009
  game_server --> ADR_0012
  game_server --> blopctl
  game_server --> modpack_manifest
  implementation_readiness --> architecture_overview
  implementation_readiness --> mvp
  pack_builder --> modpack_manifest
  pack_builder --> ADR_0006
  server_setup_guide --> deployment
  server_setup_guide --> vps_server
  server_setup_guide --> ADR_0007
  vps_server --> modpack_manifest
  vps_server --> ADR_0007
```

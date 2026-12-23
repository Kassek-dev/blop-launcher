// Modrinth categories in Polish, shared by the launcher and the admin panel (the rest shows as is).
const CAT_PL: Record<string, string> = {
  adventure: "przygoda", cursed: "dziwne", decoration: "dekoracje", economy: "ekonomia", equipment: "ekwipunek",
  food: "jedzenie", "game-mechanics": "mechanika gry", library: "biblioteki", magic: "magia", management: "zarządzanie",
  minigame: "minigry", mobs: "moby", optimization: "optymalizacja", social: "społeczność", storage: "przechowywanie",
  technology: "technologia", transportation: "transport", utility: "narzędzia", worldgen: "generowanie świata",
  "vanilla-like": "jak vanilla", realistic: "realistyczne", simplistic: "proste", themed: "tematyczne", tweaks: "poprawki",
  "semi-realistic": "półrealistyczne", cartoon: "kreskówkowe", fantasy: "fantasy", atmosphere: "atmosfera",
  bloom: "bloom", shadows: "cienie", reflections: "odbicia", "colored-lighting": "kolorowe światło", "path-tracing": "path tracing",
  pbr: "PBR", foliage: "roślinność", potato: "bardzo słabe PC", low: "słabe PC", medium: "średnie PC", high: "mocne PC",
  audio: "dźwięki", blocks: "bloki", entities: "stworzenia", environment: "otoczenie", fonts: "czcionki", gui: "interfejs",
  items: "przedmioty", locale: "języki", models: "modele", "core-shaders": "core shadery", "combat": "walka",
  challenging: "wyzwanie", "kitchen-sink": "wszystkiego po trochu", lightweight: "lekkie", multiplayer: "dla wielu graczy",
  quests: "zadania",
};

export const GROUP_PL: Record<string, string> = { categories: "Kategorie", features: "Cechy", resolutions: "Rozdzielczość", "performance impact": "Wymagania" };

/** Category tags that are loaders: not shown as categories. */
export const LOADER_TAGS = new Set(["fabric", "forge", "neoforge", "quilt", "liteloader", "modloader", "rift", "bukkit", "spigot", "paper", "purpur", "folia", "sponge", "bungeecord", "velocity", "waterfall", "iris", "optifine", "canvas", "vanilla", "minecraft", "datapack", "babric", "bta-babric", "legacy-fabric", "ornithe", "nilloader", "java-agent", "mrpack"]);

export const categoryName = (c: string, polish = true) => (polish && CAT_PL[c]) || c.replace(/-/g, " ");

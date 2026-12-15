# Gotowe skiny i peleryny do galerii Blop

Własne grafiki pikselowe (licencja **CC0** — można dowolnie używać i zmieniać), generowane skryptem
`make.py` (bez zależności): `python3 server/gallery/make.py`. Galerie: [ADR-0014](../../wiki/01-project/decisions/ADR-0014.md).

| Skiny (`skins/`, 64×64) | | Peleryny (`capes/`, 64×32) | |
|---|---|---|---|
| `explorer` | Odkrywca | `blop` | Blop |
| `miner` | Górnik | `night` | Nocne niebo |
| `knight` | Rycerz | `fire` | Ogień |
| `wizard` | Czarodziejka (model Slim) | `forest` | Las |
| `ninja` | Ninja | `ocean` | Ocean |
| `robot` | Robot | `rainbow` | Tęcza |
| `pirate` | Pirat | `aurora` | Zorza |
| `astronaut` | Astronauta | `sakura` | Kwitnąca wiśnia |
| `fox` | Lisica (model Slim) | `circuit` | Obwód |

## Wgranie na serwer

Na maszynie z usługami Blop (pliki pobierane z repozytorium na GitHubie):

```bash
cd "$(mktemp -d)"
base=https://raw.githubusercontent.com/Kassek-dev/blop-launcher/main/server/gallery
for f in skins/explorer skins/miner skins/knight skins/wizard skins/ninja skins/robot \
         skins/pirate skins/astronaut skins/fox capes/aurora capes/sakura capes/circuit \
         capes/blop capes/night capes/fire capes/forest capes/ocean capes/rainbow; do
  mkdir -p "$(dirname "$f")" && curl -fsSL -o "$f.png" "$base/$f.png"
done
sudo blopctl skin add explorer skins/explorer.png --name "Odkrywca"
sudo blopctl skin add miner    skins/miner.png    --name "Górnik"
sudo blopctl skin add knight   skins/knight.png   --name "Rycerz"
sudo blopctl skin add wizard   skins/wizard.png   --name "Czarodziejka" --slim
sudo blopctl skin add ninja    skins/ninja.png    --name "Ninja"
sudo blopctl skin add robot    skins/robot.png    --name "Robot"
sudo blopctl skin add pirate   skins/pirate.png   --name "Pirat"
sudo blopctl skin add astronaut skins/astronaut.png --name "Astronauta"
sudo blopctl skin add fox      skins/fox.png      --name "Lisica" --slim
sudo blopctl cape add blop     capes/blop.png     --name "Blop"
sudo blopctl cape add night    capes/night.png    --name "Nocne niebo"
sudo blopctl cape add fire     capes/fire.png     --name "Ogień"
sudo blopctl cape add forest   capes/forest.png   --name "Las"
sudo blopctl cape add ocean    capes/ocean.png    --name "Ocean"
sudo blopctl cape add rainbow  capes/rainbow.png  --name "Tęcza"
sudo blopctl cape add aurora   capes/aurora.png   --name "Zorza"
sudo blopctl cape add sakura   capes/sakura.png   --name "Kwitnąca wiśnia"
sudo blopctl cape add circuit  capes/circuit.png  --name "Obwód"
sudo blopctl skin list && sudo blopctl cape list
```

Galerie nie wymagają wydania paczki — launcher pokazuje je od razu (Konto). Usunięcie: `sudo blopctl skin|cape remove <id>`.

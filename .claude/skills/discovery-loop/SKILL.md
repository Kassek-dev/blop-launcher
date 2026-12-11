---
name: discovery-loop
description: Run a question-and-answer discovery loop with the Blop Launcher owner to define views, features, MVP scope, visual style or tech choices, and record every answer in the wiki. Use for project stages 3-6 (styl, technologia, widoki i funkcje, MVP) or when the user says "pętla pytań", "ustalmy widoki", "ustalmy funkcje", "ustalmy styl", "/discovery-loop".
---

# Skill: pętla ustaleń (discovery loop)

Cel: zamienić pomysły właściciela w zapisane, powiązane ustalenia w wiki — bez zgadywania.

## Argument

Obszar pętli (domyślnie zgodny z sekcją „Teraz” w `TODO.md`):
`design` → `wiki/05-design/design-references.md`, `design-system.md`
`tech` → `wiki/06-tech/tech-stack-options.md` + ADR
`views` / `features` → `wiki/07-product/views.md`, `features.md`
`mvp` → `wiki/07-product/mvp.md` + ADR

## Pętla

1. **Przygotowanie**: przeczytaj stronę(y) obszaru, zwłaszcza „Otwarte pytania”, oraz `wiki/01-project/requirements.md`.
2. **Runda pytań**: zadaj 1–4 pytania naraz narzędziem `AskUserQuestion`:
   - każde pytanie samodzielne (właściciel może nie widzieć wcześniejszego tekstu),
   - 2–4 konkretne opcje, rekomendowana pierwsza z dopiskiem „(Rekomendowane)”,
   - przy pytaniach o styl — opisz opcje obrazowo, podaj przykładowe aplikacje/launchery jako referencje,
   - zaczynaj od pytań, które odblokowują najwięcej kolejnych decyzji.
3. **Zapis po każdej rundzie** (nie na końcu!):
   - odpowiedzi → odpowiednie sekcje stron (tabela referencji, lista `V-xx`/`F-xx`, priorytety),
   - zamknięte pytania → `- [x] pytanie → odpowiedź (2026-MM-DD)`,
   - nowe pomysły → nowe wiersze z ID (`V-xx`, `F-xx`) powiązane z `R-xx`; nowe wymagania → `requirements.md`,
   - decyzje wiążące → ADR (`python3 tools/wiki.py new 01-project/decisions ADR-000N "…" --adr`), status `accepted` tylko po wyraźnym potwierdzeniu.
4. **Propozycje od siebie**: po każdej rundzie zaproponuj 1–3 pomysły (z uzasadnieniem i referencją do istniejących
   launcherów), które właściciel może przyjąć/odrzucić w następnej rundzie.
5. **Koniec pętli**, gdy: brak otwartych pytań w obszarze **lub** właściciel kończy. Wtedy:
   - podnieś `status` stron (`stub` → `draft`),
   - `python3 tools/wiki.py index && python3 tools/wiki.py check`,
   - wpis w `CHANGES.md` (ustalenia + ADR), aktualizacja `TODO.md`,
   - krótkie podsumowanie dla właściciela: co ustalono, co zostało otwarte.

## Zasady

- Nie zakładaj odpowiedzi — jeśli coś nie zostało ustalone, zostaje otwartym pytaniem.
- Trzymaj spójność ID: nie zmieniaj numeracji istniejących `V-xx`/`F-xx`; usunięte oznacz jako „odrzucone”.
- Rozmowa po polsku.

# Le scroll VGA expliqué de zéro

Ce document explique **comment fonctionnent `scroll` et `visual_scroll`** dans
`vgacon.rs`, avec des schémas mémoire verticaux à chaque étape.

> **Convention des schémas** : la mémoire est dessinée **verticalement**,
> l'adresse augmente **vers le bas** (comme un écran : haut = adresses basses,
> bas = adresses hautes). C'est le sens naturel du texte qui défile.

---

## Constantes de référence (utilisées dans tous les exemples)

```
VRAM_SIZE   = 0x20000 = 131072 octets   (la mémoire vidéo totale)
vram_base   = 0xA0000                    (début physique de la VRAM)
vram_end    = 0xC0000                    (fin physique = base + size)

cols        = 80      rows = 25          (géométrie texte)
size_row    = 80 × 2  = 160 octets       (1 ligne = 80 cellules × 2 octets)
size_window = 160 × 25 = 4000 octets     (l'écran visible = 25 lignes)

VRAM totale = 131072 / 160 ≈ 819 lignes  (25 visibles + ~794 de scrollback)
SCROLLBACK_MARGIN_LINES = 4 → margin = 4 × 160 = 640 octets
```

**Une cellule = 2 octets** (1 caractère + 1 octet d'attribut couleur).

---

## 1. Les pointeurs : qui est quoi en mémoire

La struct `VGAConsole` contient plusieurs pointeurs dans la VRAM. Voici le
schéma maître :

```
adresse
basse
  │
vram_base ──► ┌────────────────────────┐  ◄── 0xA0000
              │                        │
              │   scrollback           │   ← vieilles lignes (sorties de
              │   (historique)         │     l'écran, gardées pour Page Up)
              │                        │
visible_origin► ┌──────────────────────┐  ← où on REGARDE (Page Up actif)
              │ │ ce qui s'affiche     │ │    = ce que le CRTC scanne
              │ │ à l'écran            │ │
              │ └──────────────────────┘ │
              │                        │
origin ─────► ┌──────────────────────┐    ← le PRÉSENT (ligne live, où le
              │ █ écran live █        │      texte s'écrit en ce moment)
              │ █ (25 lignes)  █      │
index ──────► │ █ ◄ curseur    █      │    ← position du curseur dans le live
              │ █              █      │
scr_end ────► └──────────────────────┘    ← origin + size_window (fin du live)
              │                        │
              │   zone libre           │   ← pas encore utilisée
              │                        │
vram_end ───► └────────────────────────┘  ◄── 0xC0000
  │
adresse
haute
```

### Tableau des pointeurs

| Champ | Ce que c'est | Dans l'écran / mémoire |
|---|---|---|
| `vram_base` | Début physique de la VRAM | Adresse fixe `0xA0000` |
| `vram_end` | Fin physique de la VRAM | Adresse fixe `0xC0000` |
| `origin` | Début de l'écran **live** (le présent) | Là où le texte neuf s'écrit |
| `scr_end` | Fin de l'écran live (`origin + size_window`) | Bas de l'écran live (calculé) |
| `visible_origin` | Début de ce qu'on **affiche** | = `origin` normalement, recule si Page Up |
| `index` | Position du curseur | Quelque part dans le live |
| `rolled_over` | Marqueur de "couture" après un wrap | Voir §4 |

> **Clé** : il y a **DEUX** pointeurs de position : `origin` (le présent, où
> on écrit) et `visible_origin` (où on regarde). En usage normal ils sont
> **égaux**. Page Up fait reculer `visible_origin` sans toucher `origin`.

---

## 2. Le scroll HW normal (cas rapide) — `scroll`

**Quand ?** Une nouvelle ligne arrive en bas de l'écran (Entrée, output...).
L'écran doit défiler d'1 ligne vers le haut.

**L'astuce** : on ne recopie RIEN. On fait juste **avancer `origin`** d'1 ligne.
Le CRTC lit la VRAM à partir de `StartAddress` (= `origin`), donc bouger ce
pointeur "fait défiler" l'écran. C'est **O(1)**.

### Avant le scroll

```
vram_base ──► ┌────────────────────────┐
              │  scrollback (lignes 0-4)│
              │                        │
origin ─────► ┌──────────────────────┐    ← écran affiche lignes 5..29
              │ ligne 5  (haut écran) │
              │ ligne 6               │
              │   ...                 │
              │ ligne 29 (bas écran)  │
scr_end ────► └──────────────────────┘
              │  zone libre            │
vram_end ───► └────────────────────────┘
```

### Après `scroll(Up, 1)` — on avance `origin` d'1 ligne (160 octets)

```
vram_base ──► ┌────────────────────────┐
              │  scrollback (lignes 0-4)│
              │  ligne 5 ← devient      │   ← la ligne 5 N'A PAS bougé !
              │           scrollback    │      elle est juste SOUS la fenêtre
origin ─────► ┌──────────────────────┐    ← écran affiche maintenant 6..30
              │ ligne 6  (haut écran) │
              │   ...                 │
              │ ligne 29              │
              │ ████████████ ← NOUVELLE│   ← 1 ligne vide, remplie par vram_fill
scr_end ────► └──────────────────────┘
              │  zone libre            │
vram_end ───► └────────────────────────┘
```

**Ce qui a changé** :
- `origin += 160` (avance d'1 ligne) → l'écran "monte"
- La ligne 5 devient du scrollback (elle est physiquement au même endroit,
  juste au-dessus de la nouvelle fenêtre)
- La nouvelle ligne en bas est **effacée** (`vram_fill` avec le caractère vide)
- **Zéro octet de contenu recopié** — juste un pointeur déplacé

C'est ça le scroll **hardware** : déplacer le regard du CRTC, pas le contenu.

---

## 3. La compaction — quand on atteint le bout de la VRAM

**Le problème** : à force d'avancer `origin`, l'écran finit par toucher
`vram_end`. On ne peut plus avancer. Il faut **recycler** le début de la VRAM.

### Avant la compaction (origin presque tout en bas)

```
vram_base ──► ┌────────────────────────┐  offset 0
              │                        │
              │   beaucoup de          │
              │   scrollback           │
              │   (~794 lignes)        │
              │                        │
old_origin ─► ┌──────────────────────┐    offset 127040
              │ █ écran live █        │   ← presque collé à vram_end
              │ █ (25 lignes) █       │
              └──────────────────────┘    offset 131040
              │ (32 octets perdus)     │
vram_end ───► └────────────────────────┘  offset 131072
```

Avancer encore ferait sortir l'écran de la VRAM → **COMPACTION**.

### La compaction recopie l'écran visible au DÉBUT

```rust
// Code (simplifié) de la compaction dans scroll() :
words_to_copy = (size_window - delta) / 2;      // ce qui reste visible
vram_copy_fwd(old_origin + delta, vram_base, words_to_copy);  // COPIE haut→bas
origin = vram_base;                              // l'écran repart de 0
rolled_over = old_origin;                        // mémorise la "couture"
```

### Après la compaction — ⚠️ LE DOUBLON

```
vram_base ──► ┌────────────────────────┐  offset 0
origin ─────► │ █ COPIE de l'écran █    │   ← le live recopié ICI (frais)
              │ █ (24 lignes)    █     │
              │ ███████ ← 1 ligne vide │
scr_end ────► └──────────────────────┘    offset 4000
              │                        │
              │   scrollback           │
              │   (survivant)          │
              │                        │
rolled_over ► ┌──────────────────────┐    offset 127040  ◄═══ COUTURE
              │ ▒ ORIGINAL (doublon) ▒│   ← MÊME texte qu'en haut !
              │ ▒ périmé, queue morte▒│      (pas effacé par la copie)
              └──────────────────────┘    offset 131040
vram_end ───► └────────────────────────┘  offset 131072
```

**Le point crucial** : la copie ne supprime pas l'original. Donc le contenu
visible existe maintenant **DEUX FOIS** :
- En haut `[0, 3840]` : la **copie fraîche** (le nouvel écran live)
- En bas `[127200, 131040]` : l'**original périmé** (la queue morte)

`rolled_over = 127040` marque la frontière : tout ce qui est **au-dessus**
(adresse plus grande) est la queue morte / le doublon périmé.

---

## 4. `rolled_over` — le marqueur de couture

`rolled_over` répond à : **"jusqu'où va le contenu VALIDE avant le doublon ?"**

```
                                  rolled_over = 127040
                                       │
0 ─────────────────────────────────────┼──────────────► 131072
│ live │ scrollback valide              │ doublon périmé │
│      │                                │ (queue morte)  │
└──────┴────────────────────────────────┴────────────────┘
   ▲                                     ▲
 origin                            tout ça est À EXCLURE
```

- `rolled_over = 0` → **pas de wrap** : scrollback linéaire normal
- `rolled_over > 0` → **on a bouclé** : il y a une couture, et une queue morte
  au-dessus à exclure

Il est remis à `0` quand on repart propre (`set_origin`, scroll Down qui
recompacte, `resize`).

---

## 5. `visual_scroll` — Page Up / Page Down

**Différence fondamentale avec `scroll`** :

| | `scroll` | `visual_scroll` |
|---|---|---|
| Bouge `origin` (le présent) | OUI | NON |
| Écrit des cellules | OUI (lignes vides) | NON, jamais |
| Bouge `visible_origin` (le regard) | OUI (suit le présent) | OUI (uniquement lui) |
| Déclencheur | LF, texte qui sort | Touche Page Up/Down |

`visual_scroll` déplace **uniquement le regard** sur du contenu **déjà
existant**. Il ne produit rien.

### Le défi : ordre physique ≠ ordre chronologique

Après une compaction, le scrollback est **enroulé** : les lignes récentes sont
en bas (adresses basses), les vieilles en haut (adresses hautes). Page Up doit
parcourir le **temps**, pas l'**espace**. Il faut une traduction.

---

## 6. `(from, wrap)` — la traduction temps ↔ espace

C'est le cœur de `visual_scroll`. Ces 2 nombres définissent un **système de
coordonnées chronologique** :

```
adresse_physique = vram_base + (from + position_chrono) % wrap
```

- **`from`** = adresse physique de la ligne la PLUS VIEILLE (= temps zéro)
- **`wrap`** = circonférence du cercle de contenu (le modulo de rebouclage)

### Mode LINÉAIRE (`rolled_over` petit, pas encore bouclé)

```rust
(from, wrap) = (0, vram_size)
```

```
0 ──────────────────────────────────► vram_size
│ vieux →→→→→→→→ récent │ live │ libre │
└──────── scrollback ───┘             
▲
from = 0    (la ligne la plus vieille est à l'adresse 0)
wrap = vram_size  (assez grand pour que le modulo ne se déclenche JAMAIS)
```

Temps = espace, transformation identité. Le modulo ne sert pas (on ne reboucle
jamais). `wrap = vram_size` est juste une valeur "infini pratique".

### Mode ENROULÉ (`rolled_over` grand, ring plein)

```rust
(from, wrap) = (scr_end, rolled_over + line_stride)
```

```
vram_base ──► ┌────────────────────────┐  offset 0
origin ─────► │ █ écran live █          │   ← le présent (le plus récent)
scr_end ────► ├──────────────────────┤    offset 4000  ◄── from
from ───────► │ ligne la + VIEILLE     │   ← temps zéro du scrollback
              │ ...                    │      (juste après le live = ring plein)
              │ scrollback             │
              │ ...                    │
              │ ligne la + RÉCENTE     │
rolled_over ► ├──────────────────────┤    offset 127040
   (+1 ligne)  │ ▒ doublon / queue morte▒│  ◄── EXCLU par wrap
wrap = ───────┤ ▒ (jamais affiché)    ▒│      (wrap s'arrête juste avant)
127200        └──────────────────────┘    offset 131072
```

- **`from = scr_end`** : propriété du **ring plein**. Quand le cercle est
  rempli, la tête d'écriture (le live) "chasse" la queue (le plus vieux). Donc
  la ligne la plus vieille est **juste après** l'écran live.
- **`wrap = rolled_over + line_stride`** : la circonférence du contenu valide,
  s'arrêtant **avant** la queue morte / le doublon.

→ **`wrap` exclut le doublon.** Sans ça, Page Up afficherait le doublon périmé.

---

## 7. Le `+ line_stride` (le +1 ligne) — pourquoi ?

`rolled_over` pointe sur le **premier octet** de la ligne-frontière (la ligne
qui vient de scroller hors de l'écran). Cette ligne est le **haut du
scrollback** (la plus récente) et **doit** être navigable.

```
                    rolled_over = 127040 (DÉBUT de la ligne-frontière)
                         │
       ...───────────────┼──────────────►
        scrollback...    │ ligne-frontière │ doublon
                         │ [127040,127200) │
                         └─────────────────┘
                         │                 │
                  wrap sans +1      wrap avec +1
                  = 127040          = 127200
                  (coupe AVANT      (inclut la ligne
                   la ligne ✗)       ENTIÈRE ✓)
```

C'est un **off-by-one de borne inclusive** : comme `for i in start..end` où
`end` est exclusif, pour inclure la ligne qui commence à `rolled_over`, il faut
que la borne haute aille jusqu'à `rolled_over + 1 ligne`.

### Vérification chiffrée

```
AVEC +1 ligne :  wrap = 127200 → avail = 127200 - 4000 = 770 lignes ✓
SANS le +1 :     wrap = 127040 → avail = 127040 - 4000 = 769 lignes ✗ (1 perdue)
```

La ligne perdue serait précisément celle qui vient de scroller off → bug visuel
au premier Page Up.

---

## 8. Trace complète de `visual_scroll` (exemple)

**Scénario** : mode linéaire, on regarde le live à la ligne 100, l'utilisateur
fait Page Up de 25 lignes (`lines = -25`).

```
État : origin offset = 16000, visible_origin = origin (live), rolled_over = 0
       scr_end = 20000, vorigin = 16000
```

### Étape par étape

```
Bloc 1 (offsets relatifs à vram_base) :
   scr_end = 20000,  vorigin = 16000,  origin = 16000

Bloc 2 (lines == 0 ?) :
   lines = -25 ≠ 0 → on continue

Bloc 3 (marge) :
   margin = 4 × 160 = 640

Bloc 4 (from, wrap) :
   rolled_over (0) > scr_end (20000) + margin (640) ?  →  0 > 20640 ? NON
   → MODE LINÉAIRE : from = 0, wrap = 131072

Bloc 5 (position actuelle en chrono) :
   relative_visible = (16000 + 131072 - 0) % 131072 = 16000
   → on est à 16000 octets (100 lignes) du début

Bloc 6 (position désirée + clamps) :
   from_off = 16000 + (-25 × 160) = 16000 - 4000 = 12000   ← reculer à ligne 75
   avail    = (16000 + 131072 - 0) % 131072 = 16000        ← 100 lignes dispo
   avail (16000) < 2×margin (1280) ? NON → margin reste 640
   from_off (12000) < margin (640) ? NON → pas de clamp bas
   from_off (12000) > avail-margin (15360) ? NON → pas de clamp haut

Bloc 7 (adresse finale + application) :
   visible_origin = vram_base + (0 + 12000) % 131072 = 0xA0000 + 12000
   set_mem_top(visible_origin) → le CRTC affiche à partir de la ligne 75 ✓
```

### Schéma du résultat

```
AVANT Page Up                      APRÈS Page Up (-25 lignes)
vram_base ► ┌──────────────┐       vram_base ► ┌──────────────┐
            │ lignes 0-74   │                   │ lignes 0-74   │
            │               │       visible_origin►┌────────────┐
            │               │                   │ │ ligne 75   │ │ ← on regarde
visible/    │               │                   │ │  ...        │ │   ICI
origin ───► ┌────────────┐  │                   │ │ ligne 99   │ │
            │ ligne 100  │  │                   │ └────────────┘ │
            │  ...        │  │       origin ───► ┌────────────┐  │ ← le présent
            │ ligne 124  │  │                   │ ligne 100  │  │   n'a PAS bougé
            └────────────┘  │                   │  ...        │  │
            └──────────────┘                    │ ligne 124  │  │
                                                └────────────┘  │
                                                └──────────────┘

visible_origin a reculé de 25 lignes ; origin (le présent) est intact.
```

---

## 9. Résumé visuel des 3 opérations

```
┌─────────────────────────────────────────────────────────────┐
│ scroll (cas rapide)  : origin avance, 0 copie, écran défile  │
│ scroll (compaction)  : recopie le live au début, crée doublon│
│ visual_scroll        : déplace le REGARD (visible_origin)    │
│                        sans toucher au contenu               │
└─────────────────────────────────────────────────────────────┘

Tous finissent par set_mem_top(...) qui programme le CRTC StartAddress
= le registre matériel qui dit "affiche à partir de cette adresse".
```

---

## 10. Glossaire express

| Terme | Signification |
|---|---|
| **Scroll HW** | Faire défiler en bougeant le pointeur `origin`, sans copier |
| **Compaction** | Recopier le live au début de la VRAM quand on atteint le bout |
| **Doublon** | Après compaction, le live existe en 2 endroits (copie + original) |
| **Queue morte** | La zone au-dessus de `rolled_over` (le doublon périmé), exclue |
| **Ring / cercle** | Le scrollback vu comme buffer circulaire (à cause du wrap) |
| **`from`** | Adresse physique de la ligne la plus vieille (temps zéro) |
| **`wrap`** | Circonférence du cercle de contenu = modulo de rebouclage |
| **`avail`** | Nombre d'octets scrollables (taille du scrollback dispo) |
| **`margin`** | Zone tampon de 4 lignes aux bords (snap magnétique) |
| **`from_off`** | Position chronologique désirée après le déplacement |

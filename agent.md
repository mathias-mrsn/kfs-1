# Agent handoff - KFS video / VT work

Ce fichier est un recap de contexte pour un autre agent Codex. Il resume le
travail effectue sur la partie VGA / Virtual Terminal du projet KFS, les choix
d'architecture, les decisions prises avec l'utilisateur, les fonctions deja
implementees, les fonctions volontairement reportees, et les points a relire.

Le projet vise un kernel i386 32 bits. Ne pas migrer vers x86_64. Ne pas
changer la toolchain ou le target pour contourner les problemes de build. Le
projet doit rester coherent avec un kernel bas niveau, no_std, cible i386.

Derniere verification connue:

- `cargo fmt` passe, avec deux warnings rustfmt deja presents:
  - `Unknown configuration option group_import`
  - `fn_args_layout option is deprecated. Use fn_params_layout instead`
- `cargo check` passe.

Etat git au moment de ce recap:

- Plusieurs fichiers sont modifies ou non suivis. Ne pas supposer que tout est
  propre.
- Fichiers vus comme modifies:
  - `.gitignore`
  - `src/drivers/video/mod.rs`
  - `src/drivers/video/vgac.rs`
  - `src/instructions/mod.rs`
  - `src/kernel.rs`
- Fichiers / dossiers non suivis:
  - `.idea/`
  - `src/drivers/video/attrc.rs`
  - `src/drivers/video/cell.rs`
  - `src/drivers/video/console.rs`
  - `src/drivers/video/dac.rs`
  - `src/drivers/video/vgacon.rs`
  - `src/drivers/video/vt.rs`
  - `src/instructions/sync.rs`

Important: ne jamais revert les changements sans demande explicite. Il y a eu
beaucoup d'iterations, et certaines modifications peuvent venir de l'utilisateur.

## Style de collaboration avec l'utilisateur

L'utilisateur veut comprendre le bas niveau en profondeur. Il prefere avancer
fonction par fonction, en comparant avec Linux, et il veut eviter les gros blocs
magiques. Il demande souvent:

- "explique-moi ce que fait cette fonction"
- "reproduis la meme logique que Linux"
- "retire ce qui est inutile / trop complexe"
- "mets un TODO pour relire ca plus tard"

Il n'aime pas:

- les abstractions inutiles
- les structures minuscules sans vraie valeur
- les wrappers qui appellent juste une fonction du meme nom
- ajouter beaucoup de champs "pour plus tard"
- les migrations non demandees
- les changements d'architecture CPU
- les versions "simplifiees" annoncees comme telles quand il a demande la
  logique Linux

Quand on implemente, il faut rester proche de Linux mais adapter proprement au
Rust et au contexte actuel. Quand une partie Linux concerne des features
exclues, il faut l'expliquer et ne pas l'ajouter.

## Contraintes fortes du projet

- Kernel i386 32 bits.
- Projet bas niveau, no_std.
- Pas de heap allocator stable pour l'instant.
- Les Virtual Terminals devront plus tard etre geres dans une table statique
  facon `vc_cons[]`, mais sans allocation dynamique pour l'instant.
- Le logger actif dans `src/drivers/video/mod.rs` utilise encore l'ancien
  `vgac::VgaConsole`, pas encore `vt::VirtualTerminal`.
- La nouvelle VT existe mais n'est pas encore branchee comme logger principal.
- Le code doit compiler avant de rendre la main.

## Etat general des modules video

Modules video presents:

- `src/drivers/video/cell.rs`
- `src/drivers/video/console.rs`
- `src/drivers/video/vgacon.rs`
- `src/drivers/video/vgac.rs`
- `src/drivers/video/vt.rs`
- `src/drivers/video/attrc.rs`
- `src/drivers/video/dac.rs`
- `src/drivers/video/crtc.rs`
- `src/drivers/video/gfxc.rs`

Dans `src/drivers/video/mod.rs`, le logger actuel est:

```rust
use vgac::VgaConsole;

static LOGGER: Once<MutexIrq<VgaConsole>> = Once::new();
```

Donc la VT n'est pas encore utilisee par `print!` / `println!`.

## Decisions prises cote VGA

Le travail precedent a beaucoup tourne autour de Linux `vgacon.c` et du VGA
texte. Les decisions importantes:

1. On garde une console VGA texte inspiree de Linux, mais pas une copie
   complete.
2. On ne gere pas la police d'ecriture pour l'instant.
3. On ne gere pas le blank VESA avec HSYNC / VSYNC.
4. Le blank garde seulement une version palette blank / unblank cote console.
5. On ne gere pas les modes italique / gras / souligne lies aux attributs VGA.
6. On force la logique VGA texte classique avec foreground / background sans
   activer le mode blink.
7. La gestion de la palette reste cote console VGA, utile notamment pour blank.
8. La logique de status line / user base a ete retiree. Il reste une base VRAM
   qui represente l'adresse de depart.
9. `size_row` existe cote console VGA.
10. `size_window` a ete ajoute cote console VGA pour eviter de recalculer la
    taille visible partout.
11. La validation de resize garde seulement:
    - largeur modulo 2
    - taille totale qui ne depasse pas la VRAM
    - pas de restriction aux dimensions d'origine Linux.
12. Le mode graphique VGA pixel n'est pas poursuivi maintenant. Il sera traite
    plus tard via une approche type framebuffer / fbcon.

## Cellule VGA

`src/drivers/video/cell.rs` contient:

- `VGAColor`
- `Cell`
- conversion vers mot VGA `u16`
- implementation `Debug` manuelle pour `Cell`

La structure `Cell` est responsable de l'attribut et du caractere. Une ancienne
fonction du style `build_attr` a ete retiree car l'utilisateur voulait que
`Cell` porte cette responsabilite.

`Cell::to_word()` construit:

```text
bits 0..7   : caractere
bits 8..11  : foreground
bits 12..15 : background
```

Attention: on ne veut pas introduire de gestion blink / bold / italic ici pour
l'instant.

## Trait Console

`src/drivers/video/console.rs` definit l'interface backend console. C'est le
lien entre VT et VGA.

Elements importants:

- `ScreenBuffer<'a>`
- `ScrollDirection`
  - `Up`
  - `Down`
- `ScrollResult`
  - `Handled`
  - `Fallback`
- trait `Console`

Methodes principales du trait:

- `put_cell(x, y, cell)`
- `put_cells(x, y, cells)`
- `clear(x, y, count, fill)`
- `set_mem_top(visible_origin)`
- `set_origin()`
- `scrolldelta(lines)`
- `restore_screen()`
- `cursor_position(x, y)`
- `cursor(enabled)`
- `scroll(direction, lines, fill)`
- `save_screen(dst)`
- `resize(cols, rows)`
- `doresize(cols, rows)`
- `invert_region()`
- `blank(mode)`
- `unblank()`

La VT utilise actuellement:

- `put_cell`
- `put_cells`
- `cursor_position`
- `cursor`

## MutexIrq / sync

Un module `src/instructions/sync.rs` a ete ajoute lors des discussions autour
de Linux `raw_spin_lock_irq`.

Idee expliquee a l'utilisateur:

- Linux `raw_spin_lock_irq` prend un spinlock et desactive les interruptions.
- Il faut sauvegarder si les interruptions etaient actives avant le lock, sinon
  `Drop` pourrait faire `sti()` alors qu'elles etaient deja desactivees.
- Dans notre code, l'utilisateur a demande un `MutexIrq` qui s'occupe de lock le
  mutex et de faire `cli()` / `sti()`.
- L'utilisateur a demande de retirer une condition autour de `sti()` a un
  moment, mais attention: verifier le fichier actuel avant toute nouvelle
  modification.

Ne pas reouvrir ce chantier sans demande explicite.

## Virtual Terminal - philosophie actuelle

Fichier principal: `src/drivers/video/vt.rs`.

But: construire progressivement une version Rust de la logique VT Linux
(`drivers/tty/vt/vt.c`), fonction par fonction, mais sans les features exclues:

- pas de font management
- pas de palette VT
- pas de gras / italique / souligne
- pas de mode graphique
- pas de heap allocation
- pas encore de multi-console dynamique

L'utilisateur veut garder la meme logique que Linux quand une fonction est
retenue, mais avec adaptation au Rust et a notre representation:

- Linux manipule souvent des adresses / pointeurs en bytes.
- Notre VT manipule des index de `Cell`.
- Donc `vc_pos += vc_size_row` devient souvent `pos += COLS`.
- `vc_pos -= x << 1` devient `pos -= x`.

## Checklist actuelle dans vt.rs

La checklist en tete du fichier est le suivi vivant. Elle indique les fonctions
Linux a porter ou a ignorer pour l'instant.

Etat actuel:

Allocation / init:

- `[x] new`
- `[x] vc_init logic in new`
- `[x] reset_terminal`
- `[ ] vc_cons_allocated`
- `[x] visual_init logic in new`

Redraw / backend:

- `[ ] redraw_screen`
- `[x] do_update_region`
- `[x] update_region`
- `[x] con_putc`
- `[ ] con_flush (optional optimization, not needed for the first VT pass)`
- `[ ] save_screen`
- `[x] set_origin`
- `[ ] flush_scrollback`
- `[ ] scrolldelta`
- `[ ] scrollback`
- `[ ] scrollfront`

Cursor / movement:

- `[x] gotoxy`
- `[x] gotoxay`
- `[x] save_cur`
- `[x] restore_cur`
- `[x] set_cursor`
- `[x] hide_cursor`
- `[x] lf`
- `[x] ri`
- `[x] cr`
- `[x] bs`
- `[x] del`

Clear / scroll / edit:

- `[x] csi_J`
- `[ ] csi_K`
- `[ ] csi_X`
- `[ ] insert_char`
- `[ ] delete_char`
- `[ ] csi_at`
- `[ ] csi_L`
- `[ ] csi_P`
- `[ ] csi_M`
- `[x] scroll`

Simple attributes:

- `[x] default_attr`
- `[x] update_attr`
- `[ ] csi_m`
- `[ ] invert_screen`
- `[ ] vc_invert_attr`

Terminal parser:

- `[ ] csi_DEC_hl`
- `[ ] csi_hl`
- `[ ] enter_alt_screen`
- `[ ] leave_alt_screen`
- `[ ] ansi_control_string`
- `[ ] handle_ascii`
- `[ ] handle_esc`
- `[ ] csi_DEC`
- `[ ] csi_ECMA`
- `[ ] vc_reset_params`
- `[ ] do_con_trol`
- `[ ] vc_translate_ascii`
- `[ ] vc_is_control`
- `[ ] vc_con_write_normal`
- `[ ] do_con_write`

Switch / blank:

- `[ ] set_console`
- `[ ] change_console`
- `[ ] complete_change_console`
- `[ ] vt_waitactive`
- `[ ] vt_move_to_console`
- `[ ] do_blank_screen`
- `[ ] do_unblank_screen`
- `[ ] poke_blanked_console`

Screen access:

- `[ ] screen_pos`
- `[ ] getconsxy`
- `[ ] putconsxy`
- `[ ] vcs_scr_readw`
- `[ ] vcs_scr_writew`

## Structures dans vt.rs

Constantes:

- `MAX_CSI_PARAMS = 8`
- `DEFAULT_CELL = Cell::new(b' ', LightGray, Black)`
- `DEFAULT_COLOR = LightGray`
- `CSI_J_VISIBLE = 2`

`ParserState`:

- `Normal`
- `Escape`
- `Csi`

`Parser`:

- `state`
- `params`
- `param_index`
- `private`

Ce parser est initialise mais pas encore vraiment utilise. La partie parser ANSI
arrivera plus tard.

`TerminalState`:

- `x`
- `y`
- `saved_x`
- `saved_y`
- `fg`
- `bg`
- `saved_fg`
- `saved_bg`
- `reverse`
- `saved_reverse`
- `need_wrap`

Features volontairement absentes:

- underline
- italic
- bold/intensity
- blink
- charset / translate
- unicode screen buffer
- tab stops
- bell
- mouse reporting
- insert mode
- cursor visible DEC mode

## Champs de VirtualTerminal

Signature:

```rust
pub(crate) struct VirtualTerminal<C, const COLS: usize, const ROWS: usize, const BUFFER_ROWS: usize>
where
    [(); COLS * BUFFER_ROWS]:,
```

Champs:

- `num`: equivalent `vc_num`, actuellement `0`.
- `backend`: backend physique qui implemente `Console`.
- `buffer`: buffer logique `[Cell; COLS * BUFFER_ROWS]`.
- `size_row`: taille d'une ligne visible en octets (`COLS * Cell::SIZE`).
- `screen_size`: taille de la fenetre visible en octets (`ROWS * COLS * Cell::SIZE`).
- `state`: etat curseur / couleurs simples / reverse / wrap.
- `parser`: etat parser ESC/CSI.
- `origin`: index de la premiere cellule logique de l'ecran courant.
- `pos`: position logique courante dans `buffer`.
- `top`: premiere ligne de la region scrollable.
- `bottom`: ligne juste apres la region scrollable.
- `decom`: mode origine DEC; quand true, les mouvements absolus utilisent `top`.
- `visible_top`: premiere ligne du grand buffer actuellement visible.
- `erase`: cellule utilisee pour effacer.

Note utilisateur: il veut peu de champs et ne veut pas de champs inutilises.
Chaque nouveau champ doit etre justifie par une fonction Linux portee.

## Initialisation VT

`new(backend)` contient la logique de:

- `visual_init`
- `vc_init`
- `reset_terminal`

L'utilisateur a explicitement demande de ne pas garder `vc_init` ou
`visual_init` comme fonctions separees pour l'instant. La logique utile est dans
`new`.

Dans `new`:

- initialise `num = 0`
- stocke le backend
- initialise le buffer avec `DEFAULT_CELL`
- calcule `size_row`
- calcule `screen_size`
- initialise `state`
- initialise `parser`
- `origin = 0`
- `pos = 0`
- `top = 0`
- `bottom = ROWS`
- `decom = false`
- `visible_top = 0`
- `erase = DEFAULT_CELL`
- appelle `set_origin()`
- met `pos = origin`
- appelle `reset_terminal(true)`

Il y a un TODO dans le commentaire de la struct:

```rust
TODO: quand le heap allocator sera disponible, les VT devront etre gerees
dans une table type `vc_cons[]`; pour l'instant elles restent preallouees.
```

Contexte: l'utilisateur a explique qu'il y aura bien plusieurs consoles, mais
probablement preallouees statiquement, pas via heap.

## reset_terminal

Equivalent Linux partiel de `reset_terminal`.

Fait actuellement:

- `top = 0`
- `bottom = ROWS`
- reset du `Parser`
- reset du `TerminalState`
- `default_attr()`
- `update_attr()`
- `gotoxy(0, 0)`
- `save_cur()`
- si `do_clear`, `csi_J(CSI_J_VISIBLE)`

Omissions volontaires:

- unicode
- charsets
- keyboard state
- tab stops
- bell
- cursor blink
- DEC modes non encore representes
- mouse
- insert mode

L'utilisateur avait pense que `vc_init` reset peut-etre la palette. On a clarifie
que Linux initialise aussi une palette cote VT, mais que chez nous la palette est
sur la console VGA uniquement, car elle sert surtout au blank. Les fonctions VT
palette (`set_palette`, `set_cmap`, etc.) ont ete retirees / non retenues.

## set_origin

Version VT:

- `origin = 0`
- `visible_top = 0`
- recalcule `pos = origin + y * COLS + x`

Equivalent Linux: `set_origin(vc)` repositionne `vc_origin`,
`vc_visible_origin`, `vc_scr_end` et `vc_pos`. Dans notre VT, on est en index de
cellules dans `buffer`, donc plus simple.

## default_attr / update_attr

`default_attr`:

- `fg = DEFAULT_COLOR`
- `bg = Black`
- `reverse = false`

`update_attr`:

- met `erase = Cell::new(b' ', state.fg, state.bg)`

L'utilisateur a retire tout ce qui est gras / italique / souligne / blink. Ne
pas reintroduire ces champs dans VT maintenant.

## gotoxy

Deplace le curseur a une position ecran reelle:

- `x = min(x, COLS - 1)`
- `y = min(y, ROWS - 1)`
- `pos = origin + y * COLS + x`
- `need_wrap = false`

Equivalent Linux: `gotoxy(vc, new_x, new_y)` clamp dans les dimensions ou dans
la region selon mode. Notre version actuelle est simple.

## gotoxay

Equivalent Linux:

```c
gotoxy(vc, new_x, vc->vc_decom ? vc->vc_top + new_y : new_y);
```

Notre version:

```rust
let y = if self.decom { self.top + y } else { y };
self.gotoxy(x, y);
```

`decom` a ete ajoute uniquement pour cette logique. Il correspond au DEC origin
mode: quand actif, les coordonnees utilisateur sont relatives a `top`.

## save_cur / restore_cur

`save_cur` sauvegarde:

- `x`
- `y`
- `fg`
- `bg`
- `reverse`

`restore_cur` restaure:

- `fg`
- `bg`
- `reverse`
- appelle `gotoxy(saved_x, saved_y)` pour recalculer `pos`
- appelle `update_attr()`

Equivalent Linux: `restore_cur` restaure l'etat sauvegarde, recalcule position
via `gotoxy`, remet traduction charset et attributs. Chez nous les charsets ne
sont pas geres.

## putcell / con_putc

Checklist Linux: `con_putc`.
Nom Rust actuel: `putcell`.

Important: l'utilisateur a demande de renommer la fonction en `putcell` /
`put_cell` car il n'aime pas la convention `con_*`. Le fichier actuel contient
`fn putcell(...)`, pas `put_cell`.

Role:

- prend une `Cell` deja construite
- verifie `(x, y)` dans la zone visible
- appelle `backend.put_cell(x, y, cell)`

Elle ne:

- parse pas le texte
- ne bouge pas le curseur
- n'ecrit pas dans le buffer logique

C'est un rendu backend d'une cellule deja connue.

## con_flush

Decision importante: non implemente volontairement.

Contexte:

- `con_flush` Linux accumule une petite region horizontale et l'envoie d'un
  coup via `con_putcs`.
- L'utilisateur a demande si c'etait vraiment necessaire.
- Reponse: c'est surtout une optimisation de rendering.
- Decision: retirer l'implementation et laisser dans la checklist:

```rust
// - [ ] con_flush (optional optimization, not needed for the first VT pass)
```

Ne pas reimplementer sans demande explicite.

## do_update_region / update_region

Ces fonctions sont implementees, mais il y a un TODO de relecture manuelle.

`do_update_region(start, count)`:

- `start` est un index dans le buffer VT.
- `count` est un nombre de cellules.
- verifie que `start >= origin`
- calcule:
  - `offset = start - origin`
  - `x = offset % COLS`
  - `y = offset / COLS`
- verifie que la zone est visible et dans le buffer.
- parcourt les cellules.
- decoupe par ligne.
- decoupe aussi par attribut `(fg, bg)` comme Linux decoupe selon attributs /
  contraintes backend.
- appelle `backend.put_cells(start_x, y, &buffer[chunk_start..index])`.

`update_region(start, count)`:

- `hide_cursor()`
- `do_update_region(start, count)`
- `set_cursor()`

TODO present:

```rust
// TODO: relire manuellement `do_update_region` pour bien comprendre son
// decoupage par lignes et attributs avant d'ajouter plus d'appels.
```

Raison: l'utilisateur veut relire cette logique attentivement.

## set_cursor / hide_cursor

`set_cursor`:

- appelle `backend.cursor_position(state.x, state.y)`
- appelle `backend.cursor(true)`

`hide_cursor`:

- appelle `backend.cursor(false)`

Linux cache le curseur pendant `update_region` pour eviter les artefacts de
redessin.

Omissions:

- pas de softcursor
- pas de selection
- pas de console foreground checks
- pas de blank checks
- pas de graphics mode checks
- pas de `vc_deccm` pour cursor visible

Ces omissions sont coherentes avec le scope actuel.

## lf

Equivalent Linux: line feed.

Role:

- descend d'une ligne sans remettre `x` a zero.
- si le curseur est sur la derniere ligne de la region scrollable, scrolle la
  region vers le haut.
- remet `need_wrap = false`.

Version actuelle:

- si `state.y + 1 == bottom`, appelle:

```rust
self.scroll(self.top, self.bottom, ScrollDirection::Up, 1)?;
```

- sinon si `state.y < ROWS - 1`:

```rust
state.y += 1;
pos += COLS;
```

TODO present:

```rust
// TODO: relire manuellement `lf` avec la version Linux pour valider le
// comportement exact autour de `bottom`, `need_wrap` et `pos`.
```

## ri

Equivalent Linux: reverse index.

Role:

- inverse de `lf`.
- remonte d'une ligne.
- si le curseur est sur `top`, scrolle la region vers le bas.
- remet `need_wrap = false`.

Version actuelle:

- si `state.y == top`, appelle:

```rust
self.scroll(self.top, self.bottom, ScrollDirection::Down, 1)?;
```

- sinon si `state.y > 0`:

```rust
state.y -= 1;
pos -= COLS;
```

TODO present pour relecture avec Linux.

## cr

Equivalent Linux: carriage return.

Role:

- ramene le curseur au debut de la ligne courante.
- ne change pas `y`.
- remet `need_wrap = false`.

Linux:

```c
vc_pos -= x << 1;
need_wrap = x = 0;
```

Notre version:

```rust
self.pos -= self.state.x;
self.state.x = 0;
self.state.need_wrap = false;
```

TODO present pour relecture.

## bs

Equivalent Linux: backspace.

Role:

- recule le curseur d'une colonne si `x > 0`.
- n'efface pas la cellule.
- remet `need_wrap = false` seulement si un recul a eu lieu.

Linux:

```c
if (x) {
    pos -= 2;
    x--;
    need_wrap = 0;
}
```

Notre version:

```rust
if self.state.x > 0 {
    self.pos -= 1;
    self.state.x -= 1;
    self.state.need_wrap = false;
}
```

TODO present pour relecture.

## del

Equivalent Linux: `del`.

Role:

- volontairement ignore.

Linux:

```c
static inline void del(struct vc_data *vc)
{
    /* ignored */
}
```

Notre version:

```rust
fn del(&mut self)
{
}
```

La suppression reelle de caracteres viendra plus tard via `delete_char` /
`csi_P`, pas via cette fonction.

TODO present pour confirmer que la fonction reste vide.

## scroll

Equivalent Linux: `scroll`.

Role:

- decale une region de lignes dans le buffer logique.
- direction:
  - `ScrollDirection::Up`
  - `ScrollDirection::Down`
- efface les lignes liberees avec `erase`.
- redessine la region modifiee via `update_region`.

Version actuelle:

- ignore silencieusement si:
  - `top >= bottom`
  - `bottom > ROWS`
  - `lines == 0`
- `rows = bottom - top`
- si `top + lines >= bottom`, clamp `lines = rows - 1`
- calcule:
  - `start = origin + top * COLS`
  - `end = origin + bottom * COLS`
  - `delta = lines * COLS`
- verifie `end <= buffer.len()`
- direction Up:
  - `copy_within(start + delta..end, start)`
  - clear `end - delta..end`
- direction Down:
  - `copy_within(start..end - delta, start + delta)`
  - clear `start..start + delta`
- appelle `update_region(start, rows * COLS)`

TODO present:

```rust
// TODO: relire manuellement `scroll` avec la version Linux pour valider
// les bornes `top`/`bottom`, le clamp de `lines` et les zones effacees.
```

Point d'attention: la logique est fonctionnelle et compile, mais l'utilisateur a
demande explicitement des TODO de relecture sur cette zone.

## csi_J

Actuellement partiellement implemente:

- ne gere que `CSI_J_VISIBLE` (`mode == 2`)
- efface la fenetre visible en remplissant le buffer avec `erase`
- ne redessine pas encore automatiquement apres clear dans cette fonction.

Version actuelle:

```rust
if mode != CSI_J_VISIBLE {
    return;
}

let visible_start = self.visible_top * COLS;
let visible_end = visible_start + ROWS * COLS;
for index in visible_start..visible_end {
    self.buffer[index] = self.erase;
}
```

Attention: comme `reset_terminal(true)` appelle `csi_J`, mais la VT n'est pas
branchee au logger, ca n'a pas encore d'effet visible direct. Quand la VT sera
utilisee, il faudra probablement appeler `update_region` apres certains clears
selon le contexte.

## Fonctions restantes probables a faire ensuite

L'utilisateur a dit qu'on faisait une pause apres la partie curseur/mouvement.
La prochaine reprise logique pourrait etre:

1. Terminer / relire les TODO:
   - `do_update_region`
   - `lf`
   - `ri`
   - `cr`
   - `bs`
   - `del`
   - `scroll`
2. Implementer les fonctions clear/edit:
   - `csi_K`
   - `csi_X`
   - `insert_char`
   - `delete_char`
   - `csi_at`
   - `csi_L`
   - `csi_P`
   - `csi_M`
3. Ensuite seulement attaquer le parser:
   - `handle_ascii`
   - `handle_esc`
   - `csi_ECMA`
   - `csi_DEC`
   - `do_con_trol`
   - `do_con_write`

Important: l'utilisateur aime faire fonction par fonction. Ne pas tout
implementer d'un coup.

## Fonctions Linux ignorees / reportees explicitement

Palette VT:

- `set_palette`
- `set_cmap`
- `get_cmap`
- reset palette cote VT

Decision: trop surplus pour VT. La palette reste cote VGA console pour le
blank.

Fontes:

- `fontset`
- `fontget`
- `vgacon_font_op`

Decision: abandonne pour le moment. Trop complexe pour le gain actuel.

Styles:

- bold
- italic
- underline
- blink
- halfcolor
- font mask / hi font mask

Decision: pas geres. Les modes gras / italique / souligne ne doivent pas etre
ajoutes au VT pour l'instant.

Mode graphique:

- `KD_GRAPHICS`
- VGA pixel mode
- framebuffer style output

Decision: pas maintenant. Plus tard, eventuellement via une implementation type
fbcon qui ecrit pixel par pixel.

VESA blank:

- HSYNC
- VSYNC
- VESA blank/unblank

Decision: retire. On garde seulement blank de palette.

Heap allocation:

- `vc_allocate`
- `vc_deallocate`

Decision: retire pour l'instant. Le projet n'a pas encore de heap allocator. On
prevoit plutot des consoles preallouees statiquement.

`con_flush`:

- reportee comme optimisation.

## Linux source de reference

Principaux fichiers Linux consultes:

- `drivers/video/console/vgacon.c`
- `drivers/tty/vt/vt.c`

Fonctions Linux deja discutees:

- `visual_init`
- `vc_init`
- `reset_terminal`
- `con_putc`
- `con_flush`
- `do_update_region`
- `update_region`
- `hide_cursor`
- `set_cursor`
- `lf`
- `ri`
- `cr`
- `bs`
- `del`
- `gotoxy`
- `gotoxay`
- `scroll`
- `scrollback`
- `scrollfront`
- `scrolldelta`
- `fontset`
- `fontget`
- `vgacon_font_op`

Quand l'utilisateur demande "comme Linux", il faut ouvrir la source actuelle si
la fonction n'a pas deja ete lue dans ce contexte. La source Linux peut evoluer;
verifier via web si besoin.

## Notes sur les noms

L'utilisateur n'aime pas forcement les noms Linux `con_*` pour les fonctions
Rust publiques/internes. Exemple:

- Linux `con_putc`
- Rust actuel `putcell`

Mais la checklist garde les noms Linux pour tracer la correspondance.

Il faut conserver les commentaires:

```rust
/// Linux equivalent: `...`
```

Ca aide l'utilisateur a relier notre code a Linux.

## Build / run

Contexte precedent:

- L'utilisateur avait demande une migration vers Rust latest, puis a demande de
  retirer tous les changements de migration.
- Ne pas refaire de migration toolchain.
- `make run` fonctionne.
- `cargo run` avait casse avec:

```text
error: `.json` target specs require -Zjson-target-spec
```

- Une config JetBrains `.idea` a ete ajoutee pour lancer le kernel avec
  `cargo run` / l'environnement approprie. Verifier les fichiers si besoin.

Ne pas changer la cible i386.

## Tests visuels precedents

`src/kernel.rs` contient encore probablement des smoke tests VT visuels ajoutes
plus tot:

- texte simple
- newline
- carriage return
- couleurs
- reverse video
- cursor move
- saved cursor
- clear line
- scroll region
- hide/show cursor

Mais attention: le logger actif dans `mod.rs` utilise encore l'ancien
`vgac::VgaConsole`. Donc ces tests ne prouvent pas encore que `vt.rs` est
branche correctement.

L'utilisateur avait montre deux screenshots QEMU. Le premier affichait une zone
de scroll un peu diagonale / incorrecte. Le second etait plus propre. Ces images
etaient liees a des tests anterieurs, pas forcement a l'etat actuel exact.

## Points de vigilance techniques

1. Index vs adresses:
   - Linux utilise souvent des adresses en bytes.
   - Notre VT utilise des index de cellules.
   - Toujours convertir mentalement:
     - `<< 1` / `* 2` Linux = taille cellule VGA en bytes
     - chez nous souvent `+ 1`, `+ COLS`

2. `pos`:
   - represente un index dans `buffer`, pas une adresse MMIO.
   - doit rester coherent avec `origin + y * COLS + x`.

3. `origin`:
   - actuellement 0.
   - plus tard pourrait bouger pour scrollback / visible origin.

4. `visible_top`:
   - actuellement 0.
   - utilise dans `csi_J`.

5. `BUFFER_ROWS`:
   - buffer logique peut etre plus grand que la fenetre visible.
   - L'utilisateur voulait un buffer qui puisse representer plus que la partie
     visible, pour restaurer plus tard tout le contenu.

6. `update_region`:
   - cache le curseur, redessine, remet le curseur.
   - Si `do_update_region` echoue, `set_cursor` n'est pas appele. C'est le
     comportement Rust avec `?`. Si cela pose probleme plus tard, discuter avant
     de changer.

7. `scroll`:
   - appelle `update_region`, qui cache/remet le curseur.
   - donc `lf` / `ri` peuvent toucher le backend indirectement.

8. `del`:
   - vide volontairement.
   - ne pas confondre avec `delete_char`.

9. `bs`:
   - ne supprime rien.
   - recule seulement.

10. `cr`:
    - ne fait pas `lf`.
    - `\r\n` doit etre gere plus tard par le parser / writer.

## Recommandation pour reprise

Prochaine session probable:

1. Demander a l'utilisateur s'il veut relire les TODO maintenant ou continuer.
2. S'il continue la liste Linux, attaquer `csi_K` ou `csi_X`.
3. Avant chaque fonction:
   - ouvrir/verifier la version Linux
   - expliquer le role
   - dire si la fonction est necessaire ou optimisation
   - implementer seulement la logique utile
   - ajouter un TODO de relecture si l'utilisateur le souhaite ou si la logique
     est delicate
   - `cargo fmt`
   - `cargo check`

Ne pas brancher la VT comme logger principal sans demande explicite. Ce sera un
chantier separe, car il faudra exposer les methodes d'ecriture et le parser.

## Commandes utiles

Lire vite:

```sh
rg -n "pattern" src
sed -n '1,240p' src/drivers/video/vt.rs
```

Verifier:

```sh
cargo fmt
cargo check
```

Voir l'etat:

```sh
git status --short
git diff -- src/drivers/video/vt.rs
```

## Ton et preference utilisateur

L'utilisateur est francophone. Repondre en francais.

Il apprecie:

- explications bas niveau
- comparaisons C / Rust / assembleur
- exemples concrets avec fausse grille VGA
- avancer petit a petit
- commentaires courts dans le code
- TODO explicites pour relire les fonctions delicates

Il peut etre direct quand quelque chose ne lui plait pas. Ne pas le prendre
comme un signal de tout recommencer; il faut corriger precisement ce qu'il
demande.

Ne pas finir avec un long plan si l'action demandee est concrete. Faire la
modification, verifier, resumer.

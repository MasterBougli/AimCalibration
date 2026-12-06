# Aim Calibration

Application Windows qui vous aide à trouver **la sensibilité de souris idéale** pour vos jeux FPS (Valorant, Counter-Strike 2, Apex Legends, Overwatch 2, Call of Duty…), sous forme de mini-jeu de visée en plein écran.

Aucune connaissance préalable n'est nécessaire : l'application explique chaque réglage, détecte votre souris et peut même mesurer son DPI avec une simple carte bancaire.

## Télécharger

Rendez-vous dans l'onglet [**Releases**](https://github.com/MasterBougli/AimCalibration/releases), téléchargez `AimCalibration.exe` et lancez-le. Aucune installation n'est requise.

> Au premier lancement, Windows SmartScreen peut afficher un avertissement, car l'exécutable n'est pas signé : cliquez sur **Informations complémentaires**, puis **Exécuter quand même**.

## Menu principal

- **Calibrer ma sensibilité** propose **Partir de zéro** (avec mesure du DPI via **M**) et **Affiner mon réglage** à partir d'une sensibilité connue. Après le calibrage, **E** ouvre les exercices avec le réglage trouvé.
- **Entraînement** ouvre les exercices, le défi du jour et la routine guidée.
- **Historique** affiche les scores par exercice et les sensibilités trouvées.
- **Réglages et aide** regroupe le viseur, le volume, l'inversion verticale et les explications sur les réglages de souris.

Le bouton **Quitter** et la touche **Échap** ferment l'application depuis l'accueil. Dans les menus de choix, **Échap** remonte d'un niveau.

L'échauffement s'arrête dès que le rythme retrouve la moyenne des dernières sessions de flick. Après un exercice de clic, le résultat indique le dépassement de la cible, le tremblement en fin de geste et le temps d'ajustement avant le clic. La sensibilité verticale et la sensibilité en visée (zoom ×1,5 en maintenant le clic droit) se règlent avec le DPI et le FOV. Après un tir raté, le trajet du viseur s'affiche une seconde, avec la cible marquée en jaune. Le résultat indique aussi la régularité : l'écart entre les flicks rapides et les flicks lents. Le menu principal montre l'objectif de la semaine. Le menu Options règle le volume et permet d'inverser l'axe vertical. L'écran de résultat garde le tracé du pire tir raté de la session.

Les réglages (DPI, sensibilité, viseur, difficulté) sont mémorisés dans `reglages.txt`. Les scores s'ajoutent à `historique.txt`.

Les exercices proposent quatre difficultés (Facile, Normal, Difficile, Expert), ou un mode **personnalisé**. Les difficultés Difficile et Expert utilisent des cibles humanoïdes : un tir à la tête compte comme un headshot. Chaque réglage s'ajuste aussi séparément :

| Réglage | Flick | Tracking | Valeurs |
| --- | --- | --- | --- |
| Durée | ✓ | ✓ | 30 s, 60 s, 90 s, 2 min |
| Taille des cibles | ✓ | ✓ | Très grande → Minuscule |
| Cibles mobiles | ✓ | | Immobiles, Lentes, Rapides |
| Durée de vie des cibles | ✓ | | Illimitée, 2 s, 1,2 s, 0,8 s |
| Vitesse de la cible | | ✓ | Lente → Très rapide |
| Mouvements verticaux | | ✓ | Oui, Non |
| Zone d'apparition | ✓ | ✓ | Étroite, Normale, Large |

Un record est gardé par mode, difficulté prédéfinie et durée, dans `records_entrainement.txt`. Après un calibrage, votre sensibilité idéale est pré-remplie pour vous entraîner directement avec. Chaque jeu garde sa propre sensibilité, son FOV et ses multiplicateurs.

La routine de 10 minutes commence par le flick, puis enchaîne les deux exercices où vos dernières sessions sont le plus loin de votre record. Sans historique, elle reprend l'ordre Flick, Tracking, Micro, Switching, Réflexes.


Sur l'écran de résultat, **C** copie la ligne du jeu sélectionné (`Valorant · 800 DPI · 0.352`). Le bilan d'un exercice sépare aussi les flicks courts et les flicks longs, et signale un biais répété (trop à droite, trop haut) : ce biais ne se corrige pas en changeant la sensibilité.

## Trouver sa sensibilité : comment ça marche

1. **Configuration** : indiquez le DPI de votre souris, le jeu dont vous connaissez la sensibilité et sa valeur actuelle. Vous ne savez pas ? Choisissez « Je ne sais pas » et appuyez sur **M** pour détecter et mesurer votre DPI.
2. **Partir de zéro** compare à DPI constant trois réglages (8, 24 et 72 cm/360°) en ordre mélangé. Deux séries de trois manches resserrent la recherche autour du meilleur score, puis un départage est possible. Chaque réglage rencontre les mêmes cibles et un suivi latéral, avant/arrière, courbe et en zigzag. Le bilan **D** indique les écarts par trajectoire et les détours et retours en arrière sur les flicks.
   **Affiner mon réglage** (Entrée) : 40 secondes de flick, puis 24 secondes de suivi multidirectionnel. La sensibilité change pendant que vous visez. Un dépassement la baisse, un viseur qui reste avant la cible la monte. Quand les corrections deviennent minuscules, le réglage est stabilisé. Le chiffre n'apparaît qu'à la fin. Une courbe montre par où il est passé.
3. **Mesure automatique**. Trois manches testent le réglage trouvé et deux valeurs voisines, dans un ordre mélangé. Chaque manche présente la même série de cibles de clic puis huit secondes de suivi. Une manche trop peu renseignée est à rejouer. La touche **C** depuis la configuration avancée permet de partir directement du réglage saisi.
4. **Départage**. Si les deux meilleurs scores sont à trois points ou moins, les deux finalistes rejouent un autre parcours, en ordre inversé. Ces manches courtes comprennent six cibles et six secondes de suivi. Le bilan décrit la stabilité du classement ou signale une estimation provisoire.
5. **Vérification du DPI physique**. Les corrections proches de la cible sont observées sur les deux axes par fenêtres de 50 ms, hors zoom. La touche **P** à l’introduction des manches permet aussi de demander un essai à un DPI inférieur ou supérieur disponible sur votre souris. Si les petits pas du capteur paraissent trop grands, l'application propose un essai matériel. Réglez la souris, saisissez le DPI réellement activé, puis rejouez le parcours du réglage retenu. La distance en cm/360° reste identique. Un gain de plus de trois points conserve le nouveau DPI. Sinon, l'écran demande de rétablir le DPI initial. Échap permet de passer avant de changer la souris.
6. **Résultat**. Le bilan présente un seul réglage et les raisons du choix. Dans l'analyse (**D**), le délai avant de suivre un changement de direction est mesuré séparément de la vitesse de poursuite. Pour les cibles touchées, le logiciel sépare aussi le délai avant le premier mouvement dirigé du temps de mouvement jusqu’au clic réussi. Le score de vitesse et de régularité utilise ce dernier temps, y compris les corrections après un raté. Le bilan compare les scores des finalistes et indique le critère ayant le plus contribué à leur écart, ou précise que cet écart est faible. Les flicks sont décomposés en premier geste dirigé et corrections avant clic. **C** copie le réglage et **S** exporte les équivalences et le bilan de stabilité.

En suivi, la boule traverse la zone en hauteur, en largeur et en diagonale. Le score compte le temps passé sur la boule en accompagnant son déplacement. Les profils personnalisés peuvent désactiver la hauteur. Le bilan de Tracking compare le déplacement du viseur à celui de la cible sur les deux axes. Après huit segments mesurés, une tendance répétée peut suggérer un essai à ±5 % de sensibilité. Si les petites corrections horizontales se font souvent par pas de capteur trop grands par rapport à la cible, le bilan propose un essai au double du DPI avec la sensibilité en jeu correspondante. Ces essais utilisent le DPI déclaré ou mesuré. Depuis le résultat du calibrage, **D** affiche cette analyse.

**Flick en mouvement** : le viseur dérive, puis une cible apparaît dans l'axe du mouvement. **Contre-strafe** : le tir ne compte que quand la cible s'arrête et devient verte.

**Défi du jour** : les cibles sont toujours les mêmes. Le bilan compare le score à celui de la veille.

Sur le résultat, **T** ouvre la liste de transfert vers le jeu. La vitesse du pointeur Windows (1 à 20) y est affichée pour League of Legends.

La routine laisse 15 secondes de repos entre deux exercices. Le clic passe le repos.

La mesure lit les déplacements bruts du capteur de la souris : l'accélération et la vitesse du pointeur Windows n'ont aucun effet, comme dans les vrais FPS.

## Lecture du DPI actif sous Windows

Au démarrage du calibrage, une recherche en arrière-plan interroge les interfaces compatibles. Une lecture unique peut préremplir le champ DPI lorsqu'une seule souris a été identifiée. Avec **L**, consultez les réponses, choisissez le périphérique avec les flèches et validez avec **Entrée**. **R** relit le palier après un changement sur la souris. Si les deux axes diffèrent, l'écran présente X et Y et le calibrage utilise X comme référence horizontale. **M** reste disponible pour mesurer le DPI sur le tapis.

| Famille interrogée | Périmètre du lecteur |
| --- | --- |
| Logitech HID++ | Fonctions Adjustable DPI (2201) et Extended Adjustable DPI (2202), accès direct ou canaux de récepteur qui exposent ces fonctions. |
| Razer | 109 identifiants produit associés à la commande de lecture X/Y 04:85. Selon la connexion et le pilote, le rapport de contrôle peut être inaccessible. |
| Corsair Bragi | 28 identifiants de souris en liaison USB directe, dont la M65 RGB Ultra 1B9E. Le lecteur vérifie l'identifiant produit puis demande les propriétés X/Y. |
| Glorious filaires | Model O/O−, Model D et Model O Eternal avec les signatures de firmware V103, V102 et 1009 respectivement. Lecture du palier actif dans les emplacements activés. |
| ROCCAT | Kone d’origine (`2CED`), Kova[+] (`2D50`), Pyra filaire (`2C24`) et Pyra sans fil (`2CF6`). Ouvrez la lecture avec **L**, relancez-la avec **R** et passez au palier souhaité dans les huit secondes. |

### Souris compatibles avec la lecture matérielle

Les listes indiquent les variantes reconnues par le logiciel. La lecture effective dépend du micrologiciel, du mode de connexion et de l’accès accordé par Windows. Les quatre variantes ROCCAT ont été testées avec des rapports simulés. Pour la Corsair M65 RGB Ultra filaire, la détection USB a été vérifiée sur matériel et Windows a refusé la lecture pendant cet essai.

Pour Logitech, la compatibilité est détectée par les fonctions HID++ exposées par la souris ou son récepteur. Pour Glorious et ROCCAT, les modèles figurent dans le tableau ci-dessus. Pour Razer et Corsair, les références ci-dessous correspondent au champ `PID_` de l’identifiant matériel dans le Gestionnaire de périphériques Windows.

<details>
<summary>Razer — 109 variantes (VID 1532)</summary>

| Modèle ou variante | PID USB |
| --- | --- |
| ABYSSUS 2000 | `005E` |
| ABYSSUS ELITE DVA EDITION | `006A` |
| ABYSSUS ESSENTIAL | `006B` |
| ABYSSUS V2 | `005B` |
| ATHERIS RECEIVER | `0062` |
| BASILISK | `0064` |
| BASILISK ESSENTIAL | `0065` |
| BASILISK MOBILE RECEIVER | `00D4` |
| BASILISK MOBILE WIRED | `00D3` |
| BASILISK ULTIMATE RECEIVER | `0088` |
| BASILISK ULTIMATE WIRED | `0086` |
| BASILISK V2 | `0085` |
| BASILISK V3 | `0099` |
| BASILISK V3 35K | `00CB` |
| BASILISK V3 PRO 35K PHANTOM GREEN EDITION WIRED | `00D6` |
| BASILISK V3 PRO 35K PHANTOM GREEN EDITION WIRELESS | `00D7` |
| BASILISK V3 PRO 35K WIRED | `00CC` |
| BASILISK V3 PRO 35K WIRELESS | `00CD` |
| BASILISK V3 PRO WIRED | `00AA` |
| BASILISK V3 PRO WIRELESS | `00AB` |
| BASILISK V3 X HYPERSPEED | `00B9` |
| BASILISK X HYPERSPEED | `0083` |
| COBRA | `00A3` |
| COBRA HYPERSPEED WIRED | `00DA` |
| COBRA HYPERSPEED WIRELESS | `00DB` |
| COBRA PRO WIRED | `00AF` |
| COBRA PRO WIRELESS | `00B0` |
| DEATHADDER 2000 | `004F` |
| DEATHADDER 2000 ALT | `005F` |
| DEATHADDER 3500 | `0054` |
| DEATHADDER CHROMA | `0043` |
| DEATHADDER ELITE | `005C` |
| DEATHADDER ESSENTIAL | `006E` |
| DEATHADDER ESSENTIAL 2021 | `0098` |
| DEATHADDER ESSENTIAL WHITE EDITION | `0071` |
| DEATHADDER V2 | `0084` |
| DEATHADDER V2 LITE | `00A1` |
| DEATHADDER V2 MINI | `008C` |
| DEATHADDER V2 PRO WIRED | `007C` |
| DEATHADDER V2 PRO WIRELESS | `007D` |
| DEATHADDER V2 X HYPERSPEED | `009C` |
| DEATHADDER V3 | `00B2` |
| DEATHADDER V3 HYPERSPEED WIRED | `00C4` |
| DEATHADDER V3 HYPERSPEED WIRELESS | `00C5` |
| DEATHADDER V3 PRO WIRED | `00B6` |
| DEATHADDER V3 PRO WIRED ALT | `00C2` |
| DEATHADDER V3 PRO WIRELESS | `00B7` |
| DEATHADDER V3 PRO WIRELESS ALT | `00C3` |
| DEATHADDER V4 PRO WIRED | `00BE` |
| DEATHADDER V4 PRO WIRELESS | `00BF` |
| DIAMONDBACK CHROMA | `004C` |
| HYPERPOLLING WIRELESS DONGLE | `00B3` |
| IMPERATOR | `002F` |
| LANCEHEAD TE WIRED | `0060` |
| LANCEHEAD WIRED | `0059` |
| LANCEHEAD WIRELESS | `005A` |
| LANCEHEAD WIRELESS RECEIVER | `006F` |
| LANCEHEAD WIRELESS WIRED | `0070` |
| MAMBA 2012 WIRED | `0024` |
| MAMBA 2012 WIRELESS | `0025` |
| MAMBA ELITE | `006C` |
| MAMBA TE WIRED | `0046` |
| MAMBA WIRED | `0044` |
| MAMBA WIRELESS | `0045` |
| MAMBA WIRELESS RECEIVER | `0072` |
| MAMBA WIRELESS WIRED | `0073` |
| NAGA 2014 | `0040` |
| NAGA CHROMA | `0053` |
| NAGA EPIC CHROMA | `003E` |
| NAGA EPIC CHROMA DOCK | `003F` |
| NAGA HEX V2 | `0050` |
| NAGA LEFT HANDED 2020 | `008D` |
| NAGA PRO WIRED | `008F` |
| NAGA PRO WIRELESS | `0090` |
| NAGA TRINITY | `0067` |
| NAGA V2 HYPERSPEED RECEIVER | `00B4` |
| NAGA V2 PRO WIRED | `00A7` |
| NAGA V2 PRO WIRELESS | `00A8` |
| NAGA X | `0096` |
| OROCHI 2013 | `0039` |
| OROCHI CHROMA | `0048` |
| OROCHI V2 2026 RECEIVER | `00E0` |
| OROCHI V2 BLUETOOTH | `0095` |
| OROCHI V2 RECEIVER | `0094` |
| OUROBOROS | `0032` |
| PRO CLICK MINI RECEIVER | `009A` |
| PRO CLICK RECEIVER | `0077` |
| PRO CLICK V2 VERTICAL EDITION WIRED | `00C7` |
| PRO CLICK V2 VERTICAL EDITION WIRELESS | `00C8` |
| PRO CLICK V2 WIRED | `00D0` |
| PRO CLICK V2 WIRELESS | `00D1` |
| PRO CLICK WIRED | `0080` |
| TAIPAN | `0034` |
| VIPER | `0078` |
| VIPER 8K | `0091` |
| VIPER MINI | `008A` |
| VIPER MINI SE WIRED | `009E` |
| VIPER MINI SE WIRELESS | `009F` |
| VIPER ULTIMATE WIRED | `007A` |
| VIPER ULTIMATE WIRELESS | `007B` |
| VIPER V2 PRO WIRED | `00A5` |
| VIPER V2 PRO WIRELESS | `00A6` |
| VIPER V3 HYPERSPEED | `00B8` |
| VIPER V3 PRO SE WIRED | `00DE` |
| VIPER V3 PRO SE WIRELESS | `00DF` |
| VIPER V3 PRO WIRED | `00C0` |
| VIPER V3 PRO WIRELESS | `00C1` |
| VIPER V4 PRO WIRED | `00E5` |
| VIPER V4 PRO WIRELESS | `00E6` |

</details>

<details>
<summary>Corsair — 28 références (VID 1B1C)</summary>

| Modèle ou variante | PID USB |
| --- | --- |
| KATAR PRO | `1B93` |
| KATAR PRO XT | `1BAC` |
| M55 RGB PRO | `1B70` |
| M65 RGB Ultra | `1B9E` |
| IRONCLAW W U | `1B4C` |
| DARK CORE RGB PRO | `1B80` |
| DARK CORE RGB PRO SE | `1B7E` |
| HARPOON WL U | `1B5E` |
| SCIMITAR ELITE BRAGI | `1BE3` |
| Autres références reconnues par leur identifiant | `1BF0`, `1B79`, `1B7A`, `2B32`, `2B2E`, `1BB5`, `1BD6`, `1BF1`, `2B08`, `1BF2`, `1BB8`, `1BDB`, `2B22`, `1B98`, `1BB2`, `2B28`, `2B29`, `2B25`, `2B03` |

</details>

Ces périmètres décrivent les lecteurs implémentés. Une lecture matérielle est affichée uniquement après une réponse valide. L'application n'envoie aucune commande de modification des paliers, du profil ou de l'éclairage. Un refus d'accès ou l'absence de réponse laisse la saisie et la mesure physique disponibles.

## Commandes

| Touche | Action |
| --- | --- |
| ↑ ↓ / Tab / souris | Naviguer dans le menu et les champs |
| ← → | Changer de jeu ou de difficulté |
| Entrée / clic | Valider, lancer le réglage en direct |
| C | Copier le réglage du jeu sélectionné (écran de résultat). Depuis l'écran de sensibilité : mesure automatique en trois manches |
| M | Détecter la souris et mesurer le DPI |
| H / F1 | Aide sur les termes (DPI, cm/360°, eDPI, FOV) |
| Échap | Pause pendant un test, retour au menu principal, quitter depuis le menu |
| F11 | Basculer le plein écran |

## Jeux supportés

Valorant, Counter-Strike 2, Apex Legends, Overwatch 2, Call of Duty (MW / Warzone), Team Fortress 2 / Quake.

**League of Legends** n'est pas un FPS : seule la vitesse du curseur compte, et une valeur en cm/360° n'y a pas de sens. L'application donne quand même des conseils de réglage adaptés.

## Compiler depuis les sources

Nécessite [Rust](https://www.rust-lang.org/tools/install) (édition 2024).

```powershell
cargo build --release
```

L'exécutable est généré dans `target\release\aim_calibration.exe`.

## Licence

**Logiciel propriétaire — tous droits réservés.** Le code source est public uniquement pour consultation.

Vous pouvez télécharger et utiliser gratuitement l'application pour un usage personnel. Il est **interdit** de la vendre, de la modifier, de la redistribuer ou de réutiliser son code sans l'autorisation écrite de l'auteur. Voir [`LICENSE`](LICENSE) pour les conditions complètes.

Les bibliothèques tierces utilisées sont listées dans [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
